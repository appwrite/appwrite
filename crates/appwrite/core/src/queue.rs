//! Jobs for the queues the PHP workers consume.
//!
//! [`Publisher`] is what the API publishes through. It refuses every job in shadow mode (a dry
//! run's are recorded instead, [`crate::shadow::DryRun`]),
//! whichever [`Broker`] is behind it, so an edition's broker cannot publish from a shadow
//! process.
//!
//! The broker is CE's [`Redis`] unless the binary supplies another through
//! [`Hooks::broker`](crate::platform::Hooks::broker) (Cloud's queues are on NATS JetStream).
//! [`Redis`] publishes as `Utopia\Queue\Broker\Redis::enqueue()` writes a job with its default
//! codec: `LPUSH {namespace}.queue.{name}` of the JSON envelope `{pid, queue, timestamp,
//! payload}`, where `pid` is `uniqid('', true)`. A PHP worker on the same Redis takes it as if
//! PHP had published it.

use std::fmt;
use std::sync::Arc;

use php_std::json::{self, Flags};
use php_std::{Array, Never, Value};
use utopia_cache::redis::aio::ConnectionManager;

use crate::platform::BoxFuture;
use crate::shadow::{Blocked, Shadow};
use crate::{Error, ErrorType};

/// The namespace `Utopia\Queue\Queue` puts its keys under unless given another.
pub const DEFAULT_NAMESPACE: &str = "utopia-queue";

/// Why a job was not published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PublishError {
    /// The queue is full and refused the job, in the broker's words.
    Full(&'static str),
    /// Anything else. The broker may have accepted the job.
    Failed(String),
}

/// The error of a request that needed the job: PHP lets the broker's exception fail it, whose
/// code is 503 for a full queue. The message of a 500 is not shown.
impl From<PublishError> for Error {
    #[track_caller]
    fn from(error: PublishError) -> Self {
        match error {
            PublishError::Full(message) => Self::with_code(ErrorType::GeneralUnknown, message, 503),
            PublishError::Failed(message) => Self::internal(message),
        }
    }
}

impl fmt::Display for PublishError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Full(message) => message,
            Self::Failed(message) => message,
        })
    }
}

impl From<String> for PublishError {
    fn from(message: String) -> Self {
        Self::Failed(message)
    }
}

impl From<&str> for PublishError {
    fn from(message: &str) -> Self {
        Self::Failed(message.to_owned())
    }
}

/// Where jobs go: one queue connection, as PHP's `publisher_<name>` pools hold one.
///
/// `payload` is the job's payload, which [`Publisher`] has checked serializes. The broker writes
/// the envelope around it. `Err` is the reason the job was not published.
pub trait Broker: Send + Sync + 'static {
    fn publish<'a>(&'a self, queue: &'a str, payload: &'a serde_json::Value)
    -> BoxFuture<'a, Result<(), PublishError>>;

    /// [`Broker::publish`] of a payload the broker may keep: a broker that holds jobs (Cloud's
    /// usage batch) takes it without copying it. The default publishes it by reference.
    fn publish_owned<'a>(
        &'a self,
        queue: &'a str,
        payload: serde_json::Value,
    ) -> BoxFuture<'a, Result<(), PublishError>> {
        Box::pin(async move { self.publish(queue, &payload).await })
    }

    /// [`Broker::publish_owned`] for a caller that reports the failure: the job is not kept
    /// for the broker's next connection.
    fn publish_required<'a>(
        &'a self,
        queue: &'a str,
        payload: serde_json::Value,
    ) -> BoxFuture<'a, Result<(), PublishError>> {
        self.publish_owned(queue, payload)
    }

    /// Whether the broker sends to `queue`, for an action to ask before it writes what the job is about.
    fn accepts(&self, _queue: &str) -> bool {
        true
    }

    /// `getQueueSize(new Queue($queue), $failed)`: the jobs waiting on `queue`, or those it could
    /// not get through. `None` from a broker that cannot count.
    fn size<'a>(&'a self, _queue: &'a str, _failed: bool) -> BoxFuture<'a, Result<Option<u64>, String>> {
        Box::pin(async { Ok(None) })
    }
}

/// Publishes jobs through a [`Broker`], or refuses them.
#[derive(Clone)]
pub struct Publisher {
    /// `Err` with the reason when there is no broker to publish to.
    broker: Result<Arc<dyn Broker>, String>,
    /// Shadow mode: every job is refused.
    shadow: Option<Arc<Shadow>>,
}

impl Publisher {
    /// A publisher on the Redis queues, in [`DEFAULT_NAMESPACE`].
    pub fn new(redis: ConnectionManager) -> Self {
        Self::with_broker(Arc::new(Redis::new(redis)))
    }

    /// A publisher on `broker`.
    pub fn with_broker(broker: Arc<dyn Broker>) -> Self {
        Self { broker: Ok(broker), shadow: None }
    }

    /// A publisher whose every job fails with `reason`, for queues on a
    /// broker this process has none for.
    pub fn unavailable(reason: String) -> Self {
        Self { broker: Err(reason), shadow: None }
    }

    /// The publisher of a shadow process, which refuses every job.
    pub fn with_shadow(mut self, shadow: Option<Arc<Shadow>>) -> Self {
        self.shadow = shadow;
        self
    }

    /// `enqueue(new Queue($queue), $payload)`: publishes one job.
    pub async fn publish<T: serde::Serialize + ?Sized>(&self, queue: &str, payload: &T) -> Result<(), PublishError> {
        self.refuse_shadow(queue)?;
        // `to_value()` stops at 128 levels in a payload that is JSON already.
        let value = serde_json::to_value(payload)
            .or_else(|error| crate::answer::read(&serde_json::to_vec(payload)?).ok_or(error))
            .map_err(|e| e.to_string())?;
        self.publish_value(queue, value).await
    }

    /// [`Publisher::publish`] for a caller that reports the failure ([`Broker::publish_required`]).
    pub async fn publish_required<T: serde::Serialize + ?Sized>(
        &self,
        queue: &str,
        payload: &T,
    ) -> Result<(), PublishError> {
        self.refuse_shadow(queue)?;
        self.send(queue, serde_json::to_value(payload).map_err(|e| e.to_string())?, true).await
    }

    /// [`Publisher::publish`] of a payload already in JSON.
    pub async fn publish_value(&self, queue: &str, payload: serde_json::Value) -> Result<(), PublishError> {
        self.send(queue, payload, false).await
    }

    async fn send(&self, queue: &str, payload: serde_json::Value, required: bool) -> Result<(), PublishError> {
        // First, before anything reaches a broker: no broker can publish from a shadow process.
        self.refuse_shadow(queue)?;
        // A dry run records the job it would have published.
        if let Some(run) = self.shadow.as_ref().and(crate::shadow::dry_run()) {
            run.queued(queue, payload);
            return Ok(());
        }
        if queue.is_empty() || queue == "0" {
            return Err("Cannot create queue with empty name.".into());
        }
        let broker = self.broker.as_ref().map_err(Clone::clone)?;
        match required {
            true => broker.publish_required(queue, payload).await,
            false => broker.publish_owned(queue, payload).await,
        }
    }

    /// [`Broker::accepts`]; no queue without a broker.
    pub fn accepts(&self, queue: &str) -> bool {
        self.broker.as_ref().is_ok_and(|broker| broker.accepts(queue))
    }

    /// [`Broker::size`]. It reads only, so a shadow process may ask.
    pub async fn size(&self, queue: &str, failed: bool) -> Result<Option<u64>, String> {
        self.broker.as_ref().map_err(Clone::clone)?.size(queue, failed).await
    }

    /// Refuses the job of a shadow process outside a dry run.
    fn refuse_shadow(&self, queue: &str) -> Result<(), PublishError> {
        match &self.shadow {
            Some(shadow) if crate::shadow::dry_run().is_none() => {
                shadow.block(Blocked::Publish, queue);
                Err("Shadow mode publishes no jobs.".into())
            }
            _ => Ok(()),
        }
    }
}

/// CE's broker: the Redis lists `Broker\Redis` keeps.
pub struct Redis {
    connection: ConnectionManager,
    namespace: String,
    /// The mails queue, whose jobs are encrypted ([`crate::mail::seal`]).
    mails: String,
}

impl Redis {
    /// The queues on `connection`, in [`DEFAULT_NAMESPACE`].
    pub fn new(connection: ConnectionManager) -> Self {
        let mails = utopia_system::env_or("_APP_MAILS_QUEUE_NAME", "v1-mails").into_owned();
        Self { connection, namespace: DEFAULT_NAMESPACE.to_owned(), mails }
    }
}

impl Broker for Redis {
    fn publish<'a>(
        &'a self,
        queue: &'a str,
        payload: &'a serde_json::Value,
    ) -> BoxFuture<'a, Result<(), PublishError>> {
        Box::pin(async move {
            let mut payload = std::borrow::Cow::Borrowed(payload);
            if queue == self.mails {
                crate::mail::seal(payload.to_mut())?;
            }
            let bytes = encode(queue, &payload, now(), &php_std::system::uniqid("", true))?;
            let mut redis = self.connection.clone();
            utopia_cache::redis::cmd("LPUSH")
                .arg(format!("{}.queue.{queue}", self.namespace))
                .arg(bytes)
                .query_async::<i64>(&mut redis)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string().into())
        })
    }

    /// `Broker\Redis::getQueueSize()`: the waiting list, or the sum of the three lists a job
    /// leaves the queue for (`getFailedCount()`).
    fn size<'a>(&'a self, queue: &'a str, failed: bool) -> BoxFuture<'a, Result<Option<u64>, String>> {
        Box::pin(async move {
            let kinds: &[&str] = if failed { &["failed", "dead", "poison"] } else { &["queue"] };
            let mut redis = self.connection.clone();
            let mut size = 0;
            for kind in kinds {
                size += utopia_cache::redis::cmd("LLEN")
                    .arg(format!("{}.{kind}.{queue}", self.namespace))
                    .query_async::<u64>(&mut redis)
                    .await
                    .map_err(|e| e.to_string())?;
            }
            Ok(Some(size))
        })
    }
}

/// The envelope `Broker\Redis` stores for a job, JSON encoded as PHP's `json_encode()` does.
fn encode(queue: &str, payload: &serde_json::Value, timestamp: i64, pid: &str) -> Result<Vec<u8>, String> {
    let payload = match Value::<Never>::from_json(payload) {
        Value::Array(a) => a,
        Value::Object(o) if o.is_empty() => Array::new(),
        other => return Err(format!("A payload must be an array, {} given", other.debug_type())),
    };
    let mut envelope = Array::with_capacity(4);
    envelope.set("pid".into(), Value::from(pid));
    envelope.set("queue".into(), Value::from(queue));
    envelope.set("timestamp".into(), Value::Int(timestamp));
    envelope.set("payload".into(), Value::Array(payload));
    json::encode(&Value::<Never>::Array(envelope), Flags::THROW_ON_ERROR, json::DEFAULT_DEPTH)
        .map(String::into_bytes)
        .map_err(|e| e.message().to_owned())
}

/// `time()`.
fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_envelope_is_the_one_broker_redis_writes() {
        let payload = serde_json::json!({ "project": { "$id": "p1" }, "events": ["users.*.create"] });
        let bytes = encode("v1-events", &payload, 1_700_000_000, "6566b1e0a1b2c3.12345678").unwrap();
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            r#"{"pid":"6566b1e0a1b2c3.12345678","queue":"v1-events","timestamp":1700000000,"payload":{"project":{"$id":"p1"},"events":["users.*.create"]}}"#
        );
    }

    #[test]
    fn an_empty_payload_is_an_empty_array_and_a_scalar_is_refused() {
        let bytes = encode("q", &serde_json::json!({}), 1, "x").unwrap();
        assert_eq!(String::from_utf8(bytes).unwrap(), r#"{"pid":"x","queue":"q","timestamp":1,"payload":[]}"#);
        assert!(encode("q", &serde_json::json!(1), 1, "x").unwrap_err().contains("must be an array"));
    }

    /// A broker that keeps what it is given.
    #[derive(Default)]
    struct Recording(std::sync::Mutex<Vec<(String, serde_json::Value)>>);

    impl Broker for Recording {
        fn publish<'a>(
            &'a self,
            queue: &'a str,
            payload: &'a serde_json::Value,
        ) -> BoxFuture<'a, Result<(), PublishError>> {
            self.0.lock().unwrap().push((queue.to_owned(), payload.clone()));
            Box::pin(async { Ok(()) })
        }
    }

    #[utopia_async::test]
    async fn a_supplied_broker_gets_each_job() {
        let broker = Arc::new(Recording::default());
        let publisher = Publisher::with_broker(broker.clone());
        publisher.publish("v1-stats-usage", &serde_json::json!({ "events": [] })).await.unwrap();
        assert_eq!(*broker.0.lock().unwrap(), vec![("v1-stats-usage".to_owned(), serde_json::json!({ "events": [] }))]);
        // An event's payload is JSON already, nested as deep as a request may be.
        let deep = format!("{}1{}", r#"{"a":"#.repeat(500), "}".repeat(500));
        let raw = utopia_queue::json::Text::new(&deep).unwrap();
        publisher.publish("v1-webhooks", &std::collections::BTreeMap::from([("payload", raw)])).await.unwrap();
        let (_, job) = broker.0.lock().unwrap().pop().unwrap();
        assert_eq!(job["payload"].to_string(), deep);
        let deeper = format!("{}{}", "[".repeat(5_000), "]".repeat(5_000));
        let raw = utopia_queue::json::Text::new(&deeper).unwrap();
        publisher.publish("v1-webhooks", &std::collections::BTreeMap::from([("payload", raw)])).await.unwrap_err();
        assert_eq!(
            publisher.publish("", &serde_json::json!({})).await.unwrap_err().to_string(),
            "Cannot create queue with empty name."
        );
        assert_eq!(broker.0.lock().unwrap().len(), 1);
    }

    #[utopia_async::test]
    async fn shadow_mode_refuses_every_job_whichever_the_broker() {
        let broker = Arc::new(Recording::default());
        let shadow = Arc::new(Shadow::default());
        let publisher = Publisher::with_broker(broker.clone()).with_shadow(Some(shadow.clone()));
        for queue in ["v1-stats-usage", "v1-audits", "v1-webhooks"] {
            let error = publisher.publish(queue, &serde_json::json!({ "n": 1 })).await.unwrap_err();
            assert_eq!(error.to_string(), "Shadow mode publishes no jobs.");
        }
        assert!(broker.0.lock().unwrap().is_empty(), "a shadow process handed a job to its broker");
        assert_eq!(shadow.blocked(Blocked::Publish), 3);
    }

    #[utopia_async::test]
    async fn a_dry_run_records_its_jobs_and_no_broker_gets_them() {
        let broker = Arc::new(Recording::default());
        let shadow = Arc::new(Shadow::default());
        let publisher = Publisher::with_broker(broker.clone()).with_shadow(Some(shadow.clone()));
        let run = crate::shadow::DryRun::current(true);
        run.scope(publisher.publish("v1-audits", &serde_json::json!({ "event": "user.update" }))).await.unwrap();
        assert_eq!(
            run.effects()["queues"],
            serde_json::json!([{ "queue": "v1-audits", "payload": { "event": "user.update" } }])
        );
        assert!(broker.0.lock().unwrap().is_empty(), "a dry run handed a job to its broker");
        assert_eq!(shadow.blocked_total(), 0);

        // The same publisher outside a shadow process ignores the dry run: it publishes.
        let live = Publisher::with_broker(broker.clone());
        run.scope(live.publish("v1-audits", &serde_json::json!({}))).await.unwrap();
        assert_eq!(broker.0.lock().unwrap().len(), 1);
    }

    /// A broker that keeps jobs: it takes each payload as the publisher built it.
    #[derive(Default)]
    struct Keeping(std::sync::Mutex<Vec<serde_json::Value>>);

    impl Broker for Keeping {
        fn publish<'a>(&'a self, _: &'a str, _: &'a serde_json::Value) -> BoxFuture<'a, Result<(), PublishError>> {
            unreachable!("a broker that keeps jobs is handed them owned")
        }

        fn publish_owned<'a>(
            &'a self,
            _: &'a str,
            payload: serde_json::Value,
        ) -> BoxFuture<'a, Result<(), PublishError>> {
            self.0.lock().unwrap().push(payload);
            Box::pin(async { Ok(()) })
        }
    }

    #[utopia_async::test]
    async fn a_broker_that_keeps_jobs_is_handed_the_payload() {
        let broker = Arc::new(Keeping::default());
        let publisher = Publisher::with_broker(broker.clone());
        let payload = serde_json::json!({ "project": { "$id": "p1" }, "metrics": [{ "key": "network.requests" }] });
        publisher.publish_value("v1-stats-usage", payload.clone()).await.unwrap();
        publisher.publish("v1-stats-usage", &payload).await.unwrap();
        assert_eq!(*broker.0.lock().unwrap(), vec![payload.clone(), payload]);
    }

    #[utopia_async::test]
    async fn an_unavailable_publisher_refuses_every_job() {
        let publisher = Publisher::unavailable("_APP_CONNECTIONS_QUEUE uses 'nats'".to_owned());
        let error = publisher.publish("v1-audits", &serde_json::json!({})).await.unwrap_err();
        assert_eq!(error.to_string(), "_APP_CONNECTIONS_QUEUE uses 'nats'");
    }
}
