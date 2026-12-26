//! Who receives an event: the subscriptions of the open connections, by project, channel and role.
//!
//! An event names its project, its channels and the roles that may read it. Looking those up
//! costs as much as the event has receivers, however many connections the project holds.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::channels::Subscription;
use crate::filter::{Filter, Payload};
use crate::outbox::{Frame, Outbox};

/// The role of an event everybody may read (`Role::any()`).
const ANY: &str = "any";

struct Listener {
    /// The subscription's place among its connection's.
    place: usize,
    id: Arc<str>,
    filter: Arc<Filter>,
}

struct Held {
    project: String,
    roles: Vec<String>,
    channels: Vec<String>,
    outbox: Arc<Outbox>,
}

type Roles = HashMap<String, HashMap<u64, Vec<Listener>>>;

#[derive(Default)]
struct Subscriptions {
    /// Project, then channel, then role, then connection.
    projects: HashMap<String, HashMap<String, Roles>>,
    connections: HashMap<u64, Held>,
}

#[derive(Default)]
pub(crate) struct Index {
    subscriptions: Mutex<Subscriptions>,
}

/// A connection's entries in the index, taken out when this is dropped.
pub(crate) struct Listening {
    index: Arc<Index>,
    connection: u64,
}

impl Listening {
    /// A renewal may keep the existing subscriptions only while their roles still apply.
    pub(crate) fn same_roles(&self, roles: &[String]) -> bool {
        self.index.lock().connections.get(&self.connection).is_some_and(|held| held.roles == roles)
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.index.remove(self.connection);
    }
}

impl Index {
    /// Enters a connection's subscriptions under each of its roles.
    pub(crate) fn enter(
        self: &Arc<Self>,
        connection: u64,
        project: &str,
        roles: Vec<String>,
        subscriptions: &[(String, Subscription)],
        outbox: Arc<Outbox>,
    ) -> Listening {
        let mut held = Held { project: project.to_owned(), roles, channels: Vec::new(), outbox };
        let mut index = self.lock();
        let channels = index.projects.entry(project.to_owned()).or_default();
        for (place, (id, subscription)) in subscriptions.iter().enumerate() {
            let id: Arc<str> = Arc::from(id.as_str());
            let filter = Arc::new(Filter::new(&subscription.queries));
            for channel in &subscription.channels {
                let by_role = channels.entry(channel.clone()).or_default();
                for role in &held.roles {
                    by_role.entry(role.clone()).or_default().entry(connection).or_default().push(Listener {
                        place,
                        id: id.clone(),
                        filter: filter.clone(),
                    });
                }
                if !held.channels.contains(channel) {
                    held.channels.push(channel.clone());
                }
            }
        }
        if channels.is_empty() {
            index.projects.remove(project);
        }
        index.connections.insert(connection, held);
        Listening { index: self.clone(), connection }
    }

    fn remove(&self, connection: u64) {
        let mut index = self.lock();
        let Some(held) = index.connections.remove(&connection) else { return };
        let Some(channels) = index.projects.get_mut(&held.project) else { return };
        for channel in &held.channels {
            let Some(by_role) = channels.get_mut(channel) else { continue };
            for role in &held.roles {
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
            index.projects.remove(&held.project);
        }
    }

    /// Queues an event for each connection that subscribed to one of `channels` under a role
    /// the event is readable by. A connection gets one frame, naming each of its matching
    /// subscriptions once, in the order it made them. Returns how many connections it was queued for.
    pub(crate) fn deliver(
        &self,
        project: &str,
        channels: &[String],
        roles: &[String],
        payload: &str,
        tail: &Arc<str>,
    ) -> usize {
        let index = self.lock();
        let Some(subscribed) = index.projects.get(project) else { return 0 };
        let everybody = roles.iter().any(|role| role == ANY);
        // Read at most once, and only for an event that reaches a subscription with queries.
        let read = OnceCell::new();
        let mut receivers: HashMap<u64, Vec<(usize, &Arc<str>)>> = HashMap::new();
        for channel in channels {
            let Some(by_role) = subscribed.get(channel) else { continue };
            let readable: Vec<&HashMap<u64, Vec<Listener>>> = if everybody {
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
            delivered += usize::from(held.outbox.push(Frame::shared(head, tail.clone())));
        }
        delivered
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Subscriptions> {
        self.subscriptions.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
