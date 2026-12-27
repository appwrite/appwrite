//! Who receives an event: the subscriptions of the open connections, by project, channel and role.
//!
//! An event names its project, its channels and the roles that may read it. Looking those up
//! costs as much as the event has receivers, however many connections the project holds.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::{Instant, timeout_at};

use appwrite_core::platform::State;

use crate::access::{Binding, Denied, Grant, Reads, Subject, expired};
use crate::authentication::Session;
use crate::channels::{self, Subscription};
use crate::filter::{Filter, Payload};
use crate::open::{Opened, Refusal};
use crate::outbox::{Frame, Outbox};

/// The role of an event everybody may read (`Role::any()`).
const ANY: &str = "any";

struct Listener {
    /// The subscription's place among its connection's.
    place: usize,
    id: Arc<str>,
    filter: Arc<Filter>,
}

pub(crate) enum Permission {
    Active(Grant),
    Checking(u64),
    Closed(Option<(Frame, Option<i64>)>),
}

pub(crate) type Closing = HashMap<u64, Option<Frame>>;

pub(crate) enum Change {
    Subjects(Vec<Subject>),
    Reconnected,
    One(u64),
}

struct Held {
    project: String,
    roles: Arc<Vec<String>>,
    channels: HashMap<String, Arc<Vec<Listener>>>,
    binding: Option<Arc<Binding>>,
    permission: watch::Sender<Permission>,
    deadline: Option<i64>,
    outbox: Arc<Outbox>,
}

type Roles = HashMap<String, HashMap<u64, Arc<Vec<Listener>>>>;

#[derive(Default)]
struct Subscriptions {
    /// Project, then channel, then role, then connection.
    projects: HashMap<String, HashMap<String, Roles>>,
    connections: HashMap<u64, Held>,
    affected: HashMap<Subject, HashSet<u64>>,
    revision: u64,
    check: u64,
}

#[derive(Default)]
pub(crate) struct Index {
    subscriptions: Mutex<Subscriptions>,
}

/// A connection's entries in the index, taken out when this is dropped.
pub(crate) struct Listening {
    index: Arc<Index>,
    connection: u64,
    pub(crate) permission: watch::Receiver<Permission>,
    pub(crate) overlap: bool,
}

fn listeners(subscriptions: &[(String, Subscription)]) -> HashMap<String, Arc<Vec<Listener>>> {
    let mut channels: HashMap<String, Vec<Listener>> = HashMap::new();
    for (place, (id, subscription)) in subscriptions.iter().enumerate() {
        let id: Arc<str> = Arc::from(id.as_str());
        let filter = Arc::new(Filter::new(&subscription.queries));
        for channel in &subscription.channels {
            channels.entry(channel.clone()).or_default().push(Listener {
                place,
                id: id.clone(),
                filter: filter.clone(),
            });
        }
    }
    channels.into_iter().map(|(channel, listeners)| (channel, Arc::new(listeners))).collect()
}

impl Listening {
    pub(crate) fn revision(&self) -> u64 {
        self.index.revision()
    }

    /// Check the new owner's limit before releasing the old one. Delivery, refresh
    /// and subscription changes all see the same boundary between the two users.
    pub(crate) fn authenticate(&self, opened: &mut Opened, session: Session, revision: u64) -> Result<bool, Refusal> {
        let mut subscriptions = opened.subscriptions.clone();
        channels::rebind(&mut subscriptions, &opened.subscriber, &session.user);
        let channels = listeners(&subscriptions);
        let mut index = self.index.lock();
        if revision != index.revision
            || !matches!(*self.permission.borrow(), Permission::Active(_))
            || expired(session.binding.deadline)
        {
            return Ok(false);
        }
        let switching = opened.subscriber != session.user;
        let place = if switching {
            opened.owners.admit(&opened.project, Some(&session.user), "").map_err(|_| Refusal {
                code: 1013,
                message: "Too many open connections. Close an existing connection and try again.".to_owned(),
            })?
        } else {
            None
        };
        let Some(mut held) = index.remove(self.connection) else {
            return Err(Refusal::policy("Connection is closed."));
        };
        if switching {
            opened.place = place;
        }
        opened.subscriber = session.user;
        opened.subscriptions = subscriptions;
        opened.roles = session.roles;
        opened.binding = Some(session.binding.clone());
        held.binding = Some(session.binding.clone());
        held.roles = Arc::new(opened.roles.clone());
        held.deadline = session.binding.deadline;
        held.channels = channels;
        held.outbox.discard_pending();
        held.permission.send_replace(Permission::Active(Grant { roles: held.roles.clone(), deadline: held.deadline }));
        held.outbox.push(Frame::whole(session.reply));
        index.insert(self.connection, held);
        Ok(true)
    }

    /// Compile outside the lock. The acknowledgement precedes every event matched by
    /// the new subscriptions. Concurrent permission checks keep the same sender.
    pub(crate) async fn replace(&self, state: &State, subscriptions: &[(String, Subscription)], reply: String) -> bool {
        let channels = listeners(subscriptions);
        let mut permission = self.permission.clone();
        loop {
            let checking = {
                let mut index = self.index.lock();
                match &*permission.borrow_and_update() {
                    Permission::Closed(_) => return false,
                    Permission::Checking(_) => true,
                    Permission::Active(grant) if expired(grant.deadline) => false,
                    Permission::Active(_) => {
                        let Some(mut held) = index.remove(self.connection) else { return false };
                        held.channels = channels;
                        held.outbox.push(Frame::whole(reply));
                        index.insert(self.connection, held);
                        return true;
                    }
                }
            };
            if checking {
                if permission.changed().await.is_err() {
                    return false;
                }
            } else {
                self.refresh(state).await;
            }
        }
    }

    /// Recheck access after waiting for a message count. A renewable session may
    /// have been extended, while a token keeps its original deadline.
    pub(crate) async fn current(&self, state: &State, replacing: impl Fn() -> bool) -> bool {
        let mut permission = self.permission.clone();
        loop {
            let checking = match &*permission.borrow_and_update() {
                Permission::Closed(_) => return false,
                Permission::Checking(_) => true,
                Permission::Active(grant) if expired(grant.deadline) => {
                    // A replacement uses only the newly supplied session. Authentication
                    // checks its own deadline and installs the new grant under the index lock.
                    if replacing() {
                        return true;
                    }
                    false
                }
                Permission::Active(_) => return true,
            };
            if checking {
                if permission.changed().await.is_err() {
                    return false;
                }
            } else {
                self.refresh(state).await;
            }
        }
    }

    pub(crate) async fn refresh(&self, state: &State) {
        self.index.refresh(state, Change::One(self.connection)).await;
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.index.lock().remove(self.connection);
    }
}

impl Subscriptions {
    fn insert(&mut self, connection: u64, held: Held) {
        if let Some(binding) = &held.binding {
            for subject in binding.subjects(&held.roles) {
                self.affected.entry(subject).or_default().insert(connection);
            }
        }
        for (channel, listeners) in &held.channels {
            let by_role = self.projects.entry(held.project.clone()).or_default().entry(channel.clone()).or_default();
            for role in held.roles.iter() {
                by_role.entry(role.clone()).or_default().insert(connection, listeners.clone());
            }
        }
        self.connections.insert(connection, held);
    }

    fn remove(&mut self, connection: u64) -> Option<Held> {
        let held = self.connections.remove(&connection)?;
        if let Some(binding) = &held.binding {
            for subject in binding.subjects(&held.roles) {
                if let Some(ids) = self.affected.get_mut(&subject) {
                    ids.remove(&connection);
                    if ids.is_empty() {
                        self.affected.remove(&subject);
                    }
                }
            }
        }
        if let Some(channels) = self.projects.get_mut(&held.project) {
            for channel in held.channels.keys() {
                let Some(by_role) = channels.get_mut(channel) else { continue };
                for role in held.roles.iter() {
                    if let Some(connections) = by_role.get_mut(role) {
                        connections.remove(&connection);
                        if connections.is_empty() {
                            by_role.remove(role);
                        }
                    }
                }
                if by_role.is_empty() {
                    channels.remove(channel);
                }
            }
            if channels.is_empty() {
                self.projects.remove(&held.project);
            }
        }
        Some(held)
    }

    fn affected(&mut self, change: Change, check: u64) -> Vec<(u64, Arc<Binding>, bool)> {
        let mut ids = HashSet::new();
        let mut deleted = HashSet::new();
        let single = matches!(change, Change::One(_));
        if !single {
            self.revision = self.revision.wrapping_add(1);
        }
        match change {
            Change::One(id) => {
                ids.insert(id);
            }
            Change::Reconnected => ids.extend(self.connections.keys().copied()),
            Change::Subjects(subjects) => {
                for subject in subjects {
                    if let Some(matches) = self.affected.get(&subject) {
                        ids.extend(matches);
                        if matches!(subject, Subject::Team(..)) {
                            deleted.extend(matches.iter().copied());
                        }
                    }
                }
            }
        }
        ids.into_iter()
            .filter_map(|id| {
                let held = self.connections.get(&id)?;
                let binding = held.binding.clone()?;
                // A permission event supersedes an in-flight deadline lookup, never the reverse.
                if single && matches!(*held.permission.borrow(), Permission::Checking(_)) {
                    return None;
                }
                held.permission.send_replace(Permission::Checking(check));
                Some((id, binding, deleted.contains(&id)))
            })
            .collect()
    }
}

impl Index {
    pub(crate) fn revision(&self) -> u64 {
        self.lock().revision
    }

    pub(crate) fn enter(
        self: &Arc<Self>,
        connection: u64,
        opened: &Opened,
        outbox: Arc<Outbox>,
        revision: u64,
    ) -> Listening {
        let channels = listeners(&opened.subscriptions);
        let roles = Arc::new(opened.roles.clone());
        let deadline = opened.binding.as_ref().and_then(|b| b.deadline);
        let mut index = self.lock();
        // An access event may have raced the opening database reads.
        let overlap = opened.binding.is_some() && revision != index.revision;
        let (sender, permission) = watch::channel(Permission::Active(Grant { roles: roles.clone(), deadline }));
        index.insert(
            connection,
            Held {
                project: opened.project.clone(),
                roles,
                binding: opened.binding.clone(),
                channels,
                outbox,
                permission: sender,
                deadline,
            },
        );
        Listening { index: self.clone(), connection, permission, overlap }
    }

    /// The dispatcher waits for the refresh before matching this event. Writers pause while
    /// the reads run, including writers already holding a frame outside their outbox.
    pub(crate) async fn refresh(&self, state: &State, change: Change) -> Closing {
        let event = matches!(change, Change::Subjects(_));
        let (check, pending) = {
            let mut index = self.lock();
            index.check = index.check.wrapping_add(1);
            let check = index.check;
            (check, index.affected(change, check))
        };
        let mut reads = Reads::default();
        let mut closing = Closing::new();
        let until = Instant::now() + Duration::from_secs(5);
        for (id, binding, deleted) in pending {
            let result = if deleted {
                Err(Denied::Revoked)
            } else if Instant::now() >= until {
                Err(Denied::Unavailable)
            } else {
                timeout_at(until, binding.check(state, &mut reads)).await.unwrap_or(Err(Denied::Unavailable))
            };
            let mut index = self.lock();
            let Some(current) = index.connections.get(&id) else { continue };
            if !matches!(*current.permission.borrow(), Permission::Checking(active) if active == check) {
                continue;
            }
            let Some(mut held) = index.remove(id) else { continue };
            match result {
                Ok(grant) if !expired(grant.deadline) => {
                    held.roles = grant.roles.clone();
                    held.deadline = grant.deadline;
                    held.permission.send_replace(Permission::Active(grant));
                    index.insert(id, held);
                }
                Err(Denied::Revoked) if event && !expired(held.deadline) => {
                    closing.insert(id, None);
                    index.insert(id, held);
                }
                _ => {
                    held.permission.send_replace(Permission::Closed(None));
                }
            }
        }
        closing
    }

    pub(crate) fn close(&self, closing: Closing) {
        let mut index = self.lock();
        for (id, last) in closing {
            if let Some(held) = index.remove(id) {
                let frame = last.map(|frame| (frame, held.deadline));
                held.permission.send_replace(Permission::Closed(frame));
            }
        }
    }

    /// Queues an event for each connection that subscribed to one of `channels` under a role
    /// the event is readable by. A connection gets one frame, naming each of its matching
    /// subscriptions once, in the order it made them. Returns how many connections it was queued for.
    pub(crate) fn deliver(
        &self,
        project: &str,
        channels: &[String],
        roles: &Arc<Vec<String>>,
        payload: &str,
        tail: &Arc<str>,
        closing: &mut Closing,
    ) -> usize {
        let index = self.lock();
        let Some(subscribed) = index.projects.get(project) else { return 0 };
        let everybody = roles.iter().any(|role| role == ANY);
        // Read at most once, and only for an event that reaches a subscription with queries.
        let read = OnceCell::new();
        let mut receivers: HashMap<u64, Vec<(usize, &Arc<str>)>> = HashMap::new();
        for channel in channels {
            let Some(by_role) = subscribed.get(channel) else { continue };
            let readable: Vec<&HashMap<u64, Arc<Vec<Listener>>>> = if everybody {
                by_role.values().collect()
            } else {
                roles.iter().filter_map(|role| by_role.get(role)).collect()
            };
            for (connection, listeners) in readable.into_iter().flatten() {
                let matched = listeners.iter().filter(|listener| {
                    listener.filter.listens_to_all()
                        || listener.filter.passes(read.get_or_init(|| Payload::read(payload)))
                });
                receivers
                    .entry(*connection)
                    .or_default()
                    .extend(matched.map(|listener| (listener.place, &listener.id)));
            }
        }
        let mut delivered = 0;
        for (connection, mut matched) in receivers {
            let Some(held) = index.connections.get(&connection) else { continue };
            matched.sort_unstable_by_key(|(place, _)| *place);
            matched.dedup_by_key(|(place, _)| *place);
            if matched.is_empty() {
                continue;
            }
            let ids: Vec<&str> = matched.iter().map(|(_, id)| &***id).collect();
            let Ok(ids) = serde_json::to_string(&ids) else { continue };
            let head = format!("{{\"type\":\"event\",\"data\":{{\"subscriptions\":{ids}");
            let frame = Frame::shared(head, tail.clone(), roles.clone());
            if let Some(last) = closing.get_mut(&connection) {
                *last = Some(frame);
            } else {
                delivered += usize::from(held.outbox.push(frame));
            }
        }
        delivered
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Subscriptions> {
        self.subscriptions.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
