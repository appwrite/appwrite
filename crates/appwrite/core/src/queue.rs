//! Jobs for the queues the PHP workers consume.
//!
//! A job is published as `Utopia\Queue\Broker\Redis::enqueue()` writes one with its default
//! codec: `LPUSH {namespace}.queue.{name}` of the JSON envelope `{pid, queue, timestamp,
//! payload}`, where `pid` is `uniqid('', true)`. A PHP worker on the same Redis takes it as
//! if PHP had published it.

use std::sync::Arc;

use php_std::json::{self, Flags};
use php_std::{Array, Never, Value};
use utopia_cache::redis::aio::ConnectionManager;

use crate::shadow::{Blocked, Shadow};

/// The namespace `Utopia\Queue\Queue` puts its keys under unless given another.
pub const DEFAULT_NAMESPACE: &str = "utopia-queue";

/// Publishes jobs to Redis-backed queues.
#[derive(Clone)]
pub struct Publisher {
    /// `Err` with the reason when the queues are not on Redis.
    redis: Result<ConnectionManager, String>,
    namespace: String,
    /// Shadow mode: every job is refused.
    shadow: Option<Arc<Shadow>>,
}

impl Publisher {
    /// A publisher on `redis`, for queues in [`DEFAULT_NAMESPACE`].
    pub fn new(redis: ConnectionManager) -> Self {
        Self { redis: Ok(redis), namespace: DEFAULT_NAMESPACE.to_owned(), shadow: None }
    }

    /// A publisher whose every job fails with `reason`, for queues on a
    /// broker this crate does not publish to.
    pub fn unavailable(reason: String) -> Self {
        Self { redis: Err(reason), namespace: DEFAULT_NAMESPACE.to_owned(), shadow: None }
    }

    /// The publisher of a shadow process, which refuses every job.
    pub fn with_shadow(mut self, shadow: Option<Arc<Shadow>>) -> Self {
        self.shadow = shadow;
        self
    }

    /// `enqueue(new Queue($queue), $payload)`: pushes one job.
    pub async fn publish<T: serde::Serialize + ?Sized>(&self, queue: &str, payload: &T) -> Result<(), String> {
        if let Some(shadow) = &self.shadow {
            shadow.block(Blocked::Publish, queue);
            return Err("Shadow mode publishes no jobs.".to_owned());
        }
        if queue.is_empty() || queue == "0" {
            return Err("Cannot create queue with empty name.".to_owned());
        }
        let mut redis = self.redis.clone()?;
        let bytes = encode(queue, payload, now(), &php_std::system::uniqid("", true))?;
        let key = format!("{}.queue.{queue}", self.namespace);
        utopia_cache::redis::cmd("LPUSH")
            .arg(key)
            .arg(bytes)
            .query_async::<i64>(&mut redis)
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

/// The envelope `Broker\Redis` stores for a job, JSON encoded as PHP's `json_encode()` does.
fn encode<T: serde::Serialize + ?Sized>(
    queue: &str,
    payload: &T,
    timestamp: i64,
    pid: &str,
) -> Result<Vec<u8>, String> {
    let json = serde_json::to_value(payload).map_err(|e| e.to_string())?;
    let payload = match Value::<Never>::from_json(&json) {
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
        assert!(encode("q", &1, 1, "x").unwrap_err().contains("must be an array"));
    }

    #[utopia_async::test]
    async fn an_unavailable_publisher_refuses_every_job() {
        let publisher = Publisher::unavailable("_APP_CONNECTIONS_QUEUE uses 'nats'".to_owned());
        let error = publisher.publish("v1-audits", &serde_json::json!({})).await.unwrap_err();
        assert_eq!(error, "_APP_CONNECTIONS_QUEUE uses 'nats'");
    }
}
