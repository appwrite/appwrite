//! From the pub/sub server to the connections' outboxes.
//!
//! One task only reads what the API publishes and queues it. Another takes the queue, reads
//! each event once and hands it to its receivers. The reader never does an event's work, so a
//! pub/sub server that drops a subscriber for reading too slowly has no reason to drop this one.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use futures_util::StreamExt;
use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::mpsc::{Receiver, Sender, channel};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, TryAcquireError};
use tokio::task::JoinHandle;
use tokio::time::Instant;

use appwrite_core::database::Project;
use appwrite_core::platform::State;
use utopia_cache::redis::RedisResult;
use utopia_cache::redis::aio::PubSub;
use utopia_database::datetime::Timestamp;

use crate::access::Subject;
use crate::index::{Change, Index};
use crate::open::GUESTS;

/// The channel the API publishes a project's events on (`Realtime::send` in PHP).
const CHANNEL: &str = "realtime";
/// The most bytes of events that may wait between the reader and the dispatcher.
const QUEUE_BYTES: usize = 64 * 1024 * 1024;
/// The most events that may wait there.
const QUEUE_EVENTS: usize = 16_384;
const RETRY: Duration = Duration::from_secs(1);
/// How long connecting and subscribing may take.
const CONNECT: Duration = Duration::from_secs(5);
/// How often the pub/sub server is pinged, and how long its answer may take.
const BEAT: Duration = Duration::from_secs(5);
/// How much room the queue must have again before the reader connects after it overflowed.
const RESUME_BYTES: u32 = (QUEUE_BYTES / 2) as u32;
const RESUME_EVENTS: usize = QUEUE_EVENTS / 2;
/// How often unreadable events are reported.
const REPORT: Duration = Duration::from_secs(60);

enum Queued {
    Message(Vec<u8>, OwnedSemaphorePermit),
    Subscribed,
}

#[derive(Deserialize)]
struct Event<'a> {
    project: String,
    #[serde(default, rename = "permissionsChanged")]
    changed: serde_json::Value,
    #[serde(rename = "userId")]
    user: Option<String>,
    #[serde(deserialize_with = "names")]
    roles: Vec<String>,
    #[serde(borrow)]
    data: &'a RawValue,
}

#[derive(Deserialize)]
struct Data<'a> {
    #[serde(deserialize_with = "names")]
    channels: Vec<String>,
    #[serde(default, deserialize_with = "names")]
    events: Vec<String>,
    #[serde(borrow, default)]
    payload: Option<&'a RawValue>,
    #[serde(default)]
    subscriptions: Option<IgnoredAny>,
}

/// A list of names as PHP encodes it: an array, or an object when the array's keys had gaps.
fn names<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Names {
        List(Vec<String>),
        Keyed(BTreeMap<String, String>),
    }
    Ok(match Names::deserialize(deserializer)? {
        Names::List(names) => names,
        Names::Keyed(names) => names.into_values().collect(),
    })
}

fn millis(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

/// Ends its task when it is dropped.
struct Task<T>(JoinHandle<T>);

impl<T> Drop for Task<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// PHP sends this SDK connectivity check locally, even without pub/sub.
/// Use the ordinary delivery path for query filters and subscription IDs.
pub(crate) async fn sdk_checks(state: Arc<State>, index: Arc<Index>) {
    let period = Duration::from_secs(5);
    let mut ticks = tokio::time::interval_at(Instant::now() + period, period);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        ticks.tick().await;
        let event = serde_json::json!({
            "project": Project::CONSOLE,
            "roles": [GUESTS],
            "data": {
                "events": ["test.event"],
                "channels": ["tests"],
                "timestamp": Timestamp::now().format_tz(),
                "payload": {"response": "WS:/v1/realtime:passed"}
            }
        });
        if hand(event.to_string().as_bytes(), &index, &state).await.is_err() {
            tracing::warn!("Could not read the Realtime SDK check");
        }
    }
}

/// Reads and delivers events until it is dropped: a reader and a dispatcher, each in a task of
/// its own, so that a busy dispatcher never keeps the reader from emptying the pub/sub client.
/// When either ends, both start again. It ends by itself only without a pub/sub server.
pub(crate) async fn keep(state: Arc<State>, index: Arc<Index>) {
    loop {
        let (queue, queued) = channel(QUEUE_EVENTS);
        let mut reader = Task(tokio::spawn({
            let state = state.clone();
            async move { read(&state, queue).await }
        }));
        let mut dispatcher = Task(tokio::spawn({
            let index = index.clone();
            let state = state.clone();
            async move { dispatch(queued, &index, &state).await }
        }));
        let read = tokio::select! {
            ended = &mut reader.0 => ended,
            ended = &mut dispatcher.0 => match ended {
                // It ends by itself only after the reader, whose end then says why.
                Ok(()) => (&mut reader.0).await,
                Err(error) => {
                    tracing::error!(%error, "the event dispatcher ended: starting event delivery again");
                    tokio::time::sleep(RETRY).await;
                    continue;
                }
            },
        };
        match read {
            Ok(Ended::Unconfigured) => return,
            Ok(Ended::Unqueued) => tracing::error!("the event queue was closed: starting event delivery again"),
            Err(error) => tracing::error!(%error, "the event reader ended: starting event delivery again"),
        }
        tokio::time::sleep(RETRY).await;
    }
}

/// Why the reader ended.
enum Ended {
    /// No pub/sub server is configured, so there is nothing to read.
    Unconfigured,
    /// Nobody takes the queue any more.
    Unqueued,
}

async fn read(state: &State, queue: Sender<Queued>) -> Ended {
    let room = Arc::new(Semaphore::new(QUEUE_BYTES));
    let mut lost: Option<Instant> = None;
    let mut overflows = 0_u64;
    let mut overflowed = false;
    loop {
        // After an overflow nothing is read until the dispatcher has caught up.
        if std::mem::take(&mut overflowed) {
            let (Ok(bytes), Ok(places)) =
                (room.acquire_many(RESUME_BYTES).await, queue.reserve_many(RESUME_EVENTS).await)
            else {
                return Ended::Unqueued;
            };
            drop((bytes, places));
        }
        let subscriber = match tokio::time::timeout(CONNECT, subscribed(state)).await {
            Ok(Some(Ok(subscriber))) => subscriber,
            Ok(None) => {
                tracing::warn!("no pub/sub server is configured: no events will be delivered");
                return Ended::Unconfigured;
            }
            Ok(Some(Err(error))) => {
                lost.get_or_insert_with(Instant::now);
                tracing::warn!(%error, "pub/sub connection failed");
                tokio::time::sleep(RETRY).await;
                continue;
            }
            Err(_) => {
                lost.get_or_insert_with(Instant::now);
                tracing::warn!(seconds = CONNECT.as_secs(), "pub/sub connection failed: no answer in time");
                continue;
            }
        };
        // Recheck before the first event following a gap, including a task restart.
        if queue.send(Queued::Subscribed).await.is_err() {
            return Ended::Unqueued;
        }
        match lost.take() {
            Some(since) => tracing::warn!(
                seconds = since.elapsed().as_secs_f64(),
                "pub/sub connection is back: the events published meanwhile were not delivered"
            ),
            None => tracing::info!("pub/sub connection established"),
        }
        // In a block of its own, so the connection is given up before the reader waits to try again.
        {
            let (mut sink, mut messages) = subscriber.split();
            // A server that vanishes without closing the connection sends nothing, as a quiet one
            // does. So after a beat without a message it is pinged. A message proves it alive as
            // an answer does: under a backlog the answer may come late, behind the messages.
            let connected = Instant::now();
            let heard = AtomicU64::new(0);
            let since = |heard: &AtomicU64| connected + Duration::from_millis(heard.load(Ordering::Relaxed));
            let silent = async {
                loop {
                    tokio::time::sleep_until(since(&heard) + BEAT).await;
                    if since(&heard).elapsed() < BEAT {
                        continue;
                    }
                    let asked = Instant::now();
                    let answer = tokio::time::timeout(BEAT, sink.ping::<utopia_cache::redis::Value>()).await;
                    if matches!(answer, Ok(Ok(_))) {
                        heard.fetch_max(millis(connected.elapsed()), Ordering::Relaxed);
                    } else if since(&heard) < asked {
                        return;
                    }
                }
            };
            tokio::pin!(silent);
            // The pub/sub client reads ahead without a bound of its own, so the reader never waits:
            // it empties the client's stream into the queue, and gives up the connection, with all
            // the client holds, when an event finds no room there.
            loop {
                let message = tokio::select! {
                    message = messages.next() => message,
                    () = &mut silent => {
                        tracing::warn!(seconds = BEAT.as_secs(), "pub/sub server did not answer a ping");
                        None
                    }
                };
                let Some(message) = message else { break };
                heard.fetch_max(millis(connected.elapsed()), Ordering::Relaxed);
                match enqueue(message.get_payload_bytes().to_vec(), &room, &queue) {
                    Ok(()) => {}
                    Err(Full::Closed) => return Ended::Unqueued,
                    Err(bound) => {
                        overflows += 1;
                        overflowed = true;
                        tracing::warn!(
                            queue_full = overflows,
                            bound = bound.name(),
                            "the event queue is full: the pub/sub connection is dropped with the events it held, \
                             and those published until it is back are not delivered"
                        );
                        break;
                    }
                }
            }
        }
        lost = Some(Instant::now());
        if !overflowed {
            tracing::warn!("pub/sub connection lost");
            tokio::time::sleep(RETRY).await;
        }
    }
}

/// A connection to the pub/sub server that listens on [`CHANNEL`]. None without such a server.
async fn subscribed(state: &State) -> Option<RedisResult<PubSub>> {
    let mut subscriber = match state.subscriber().await? {
        Ok(subscriber) => subscriber,
        Err(error) => return Some(Err(error)),
    };
    Some(subscriber.subscribe(CHANNEL).await.map(|()| subscriber))
}

/// Why an event was not queued.
enum Full {
    Bytes,
    Events,
    /// Nobody takes the queue any more.
    Closed,
}

impl Full {
    fn name(&self) -> &'static str {
        match self {
            Self::Bytes => "bytes",
            Self::Events => "events",
            Self::Closed => "closed",
        }
    }
}

/// Queues one published event, if the queue has room for it. An event larger than the queue
/// fits into an empty one.
fn enqueue(payload: Vec<u8>, room: &Arc<Semaphore>, queue: &Sender<Queued>) -> Result<(), Full> {
    let size = u32::try_from(payload.len().min(QUEUE_BYTES)).unwrap_or(u32::MAX);
    let permit = room.clone().try_acquire_many_owned(size).map_err(|error| match error {
        TryAcquireError::Closed => Full::Closed,
        TryAcquireError::NoPermits => Full::Bytes,
    })?;
    queue.try_send(Queued::Message(payload, permit)).map_err(|error| match error {
        TrySendError::Full(_) => Full::Events,
        TrySendError::Closed(_) => Full::Closed,
    })
}

/// A count of something that is worth a log line only once in a while.
#[derive(Default)]
struct Seldom {
    count: u64,
    reported: Option<Instant>,
}

impl Seldom {
    /// Counts once more. The count so far, when it is time to report it again.
    fn count(&mut self) -> Option<u64> {
        self.count += 1;
        if self.reported.is_some_and(|reported| reported.elapsed() < REPORT) {
            return None;
        }
        self.reported = Some(Instant::now());
        Some(self.count)
    }
}

async fn dispatch(mut queued: Receiver<Queued>, index: &Index, state: &State) {
    let mut unreadable = Seldom::default();
    while let Some(next) = queued.recv().await {
        let Queued::Message(payload, room) = next else {
            index.refresh(state, Change::Reconnected).await;
            continue;
        };
        if hand(&payload, index, state).await.is_err()
            && let Some(unreadable) = unreadable.count()
        {
            tracing::warn!(unreadable, "events were dropped: they could not be read");
        }
        drop(room);
    }
}

/// Hands one published event to its receivers; returns how many got it.
async fn hand(payload: &[u8], index: &Index, state: &State) -> serde_json::Result<usize> {
    let event: Event = serde_json::from_slice(payload)?;
    let data: Data = serde_json::from_str(event.data.get())?;
    let fields = if data.subscriptions.is_some() {
        let mut fields: serde_json::Map<String, serde_json::Value> = serde_json::from_str(event.data.get())?;
        fields.shift_remove("subscriptions");
        let text = serde_json::to_string(&fields)?;
        text[1..text.len() - 1].to_owned()
    } else {
        let text = event.data.get();
        text[1..text.len() - 1].trim().to_owned()
    };
    // Written once for all receivers: only the subscription IDs in front differ.
    let tail: Arc<str> = if fields.is_empty() { Arc::from("}}") } else { Arc::from(format!(",{fields}}}}}")) };
    let payload = data.payload.map_or("", RawValue::get);
    let subjects = subjects(&event, &data, payload);
    let mut closing =
        if subjects.is_empty() { Default::default() } else { index.refresh(state, Change::Subjects(subjects)).await };
    let delivered = index.deliver(&event.project, &data.channels, &Arc::new(event.roles), payload, &tail, &mut closing);
    if !closing.is_empty() {
        index.close(closing);
    }
    Ok(delivered)
}

fn subjects(event: &Event<'_>, data: &Data<'_>, payload: &str) -> Vec<Subject> {
    let mut subjects = Vec::new();
    // Membership events may name the action instead of sending a boolean.
    let changed = match &event.changed {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(flag) => *flag,
        serde_json::Value::String(action) => !action.is_empty() && action != "0",
        value => value.as_i64() != Some(0),
    };
    if changed {
        if let Some(user) = &event.user {
            subjects.push(Subject::User(event.project.clone(), user.clone()));
        } else if let Some(id) = data.channels.iter().find_map(|name| name.strip_prefix("projects."))
            && !id.is_empty()
            && id != "console"
        {
            subjects.push(Subject::Project(id.to_owned()));
        }
    }
    // A team ID can contain dots. A membership deletion must not close the team.
    if data.events.iter().any(|name| name.starts_with("teams.") && name.ends_with(".delete"))
        && let Ok(document) = serde_json::from_str::<serde_json::Value>(payload)
        && let Some(id) = document.get("$id").and_then(|id| id.as_str())
        && !id.is_empty()
        && data.events.contains(&format!("teams.{id}.delete"))
    {
        subjects.push(Subject::Team(event.project.clone(), id.to_owned()));
    }
    subjects
}
