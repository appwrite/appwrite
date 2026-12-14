//! Queue publisher and backpressure size probe for `v1-stats-resources`, matching
//! `Appwrite\Event\Publisher\StatsResources` + `Appwrite\Event\Message\StatsResources`.

use std::fmt;
use std::future::Future;

use async_nats::jetstream::context::{ConsumerInfoErrorKind, GetStreamErrorKind};
use async_nats::jetstream::{self, Context, ErrorCode};
use redis::AsyncCommands;
use redis::aio::ConnectionManager;
use serde_json::{Value, json};
use utopia_dsn::Dsn;
use utopia_queue::{Provision, Publisher};

/// Redis list prefix matching `Utopia\Queue\Broker\Redis::QUEUE_NAMESPACE`.
const REDIS_QUEUE_PREFIX: &str = "utopia-queue.queue.";
/// JetStream durable consumer name whose pending count backs `Broker\Nats::getSize()`.
const NATS_CONSUMER: &str = "worker";

/// Error returned when probing queue depth or publishing a message fails.
#[derive(Debug, Clone)]
pub struct QueueError(pub String);

impl fmt::Display for QueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for QueueError {}

/// Abstract queue sink so dispatch logic is unit-testable without a broker.
pub trait StatsQueue: Send + Sync {
    /// Number of unstarted messages waiting on the queue (used for advisory backpressure).
    fn pending(&self) -> impl Future<Output = Result<u64, QueueError>> + Send;

    /// Enqueues a resource-stats sweep message for `project_id`.
    fn enqueue(&self, project_id: &str) -> impl Future<Output = Result<(), QueueError>> + Send;
}

/// Builds the exact `Appwrite\Event\Message\StatsResources::toArray()` JSON payload for a project.
pub fn payload(project_id: &str) -> Value {
    json!({
        "project": { "$id": project_id },
        "gauges": [],
    })
}

/// JetStream work stream name matching `Utopia\Queue\Broker\Nats::workStream()`.
pub fn work_stream(queue: &str) -> String {
    format!("Q_{}", stream_token(queue).to_uppercase())
}

/// Byte-by-byte token sanitization matching `Broker\Nats::streamToken()` (PHP `preg_replace` without `/u`).
fn stream_token(name: &str) -> String {
    name.bytes()
        .map(|byte| if byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-' { byte as char } else { '_' })
        .collect()
}

/// Production queue backed by `utopia_queue::Publisher` plus a broker-native pending count probe.
pub struct UtopiaStatsQueue {
    queue_name: String,
    publisher: Publisher,
    probe: SizeProbe,
}

enum SizeProbe {
    Nats { js: Box<Context>, stream: String },
    Redis { conn: ConnectionManager, key: String },
}

impl UtopiaStatsQueue {
    /// Connects to a `nats://` or `redis://` queue DSN.
    ///
    /// On NATS, shares a single JetStream connection between publishing and the consumer size probe.
    pub async fn connect(dsn: &str, queue_name: impl Into<String>) -> Result<Self, String> {
        let queue_name = queue_name.into();
        let parsed = Dsn::parse(dsn).map_err(|err| format!("Invalid queue DSN: {err}"))?;
        match parsed.scheme() {
            "nats" => {
                let provision = Provision::from_dsn(&parsed)
                    .map_err(|err| format!("Invalid NATS queue provision options: {err}"))?;
                let (options, server) = nats_options(&parsed);
                let client = options
                    .retry_on_initial_connect()
                    .connect(server)
                    .await
                    .map_err(|err| format!("Failed to connect NATS queue client: {err}"))?;
                let js = jetstream::new(client);
                let publisher = Publisher::nats(js.clone(), provision);
                let stream = work_stream(&queue_name);
                Ok(Self { queue_name, publisher, probe: SizeProbe::Nats { js: Box::new(js), stream } })
            }
            "redis" => {
                let publisher =
                    Publisher::connect(dsn).await.map_err(|err| format!("Failed to connect queue publisher: {err}"))?;
                let client = redis::Client::open(dsn).map_err(|err| format!("Invalid Redis queue DSN: {err}"))?;
                let conn = client
                    .get_connection_manager()
                    .await
                    .map_err(|err| format!("Failed to connect Redis queue probe: {err}"))?;
                let key = format!("{REDIS_QUEUE_PREFIX}{queue_name}");
                Ok(Self { queue_name, publisher, probe: SizeProbe::Redis { conn, key } })
            }
            scheme => Err(format!("Unsupported queue scheme '{scheme}': expected nats or redis")),
        }
    }
}

impl StatsQueue for UtopiaStatsQueue {
    async fn pending(&self) -> Result<u64, QueueError> {
        match &self.probe {
            SizeProbe::Nats { js, stream } => nats_pending(js, stream).await,
            SizeProbe::Redis { conn, key } => {
                let mut conn = conn.clone();
                conn.llen::<_, u64>(key).await.map_err(|err| QueueError(format!("Redis LLEN {key} failed: {err}")))
            }
        }
    }

    async fn enqueue(&self, project_id: &str) -> Result<(), QueueError> {
        let message = payload(project_id);
        self.publisher.publish(&self.queue_name, &message).await.map(|_| ()).map_err(|err| QueueError(err.to_string()))
    }
}

/// Reads `num_pending` from the `worker` durable consumer on the work stream, treating a missing
/// stream or consumer (404) as 0 pending messages (`Broker\Nats::getSize()`).
async fn nats_pending(js: &Context, stream_name: &str) -> Result<u64, QueueError> {
    let stream = match js.get_stream(stream_name).await {
        Ok(stream) => stream,
        Err(err) if matches!(err.kind(), GetStreamErrorKind::JetStream(js_err) if js_err.error_code() == ErrorCode::STREAM_NOT_FOUND) =>
        {
            return Ok(0);
        }
        Err(err) => return Err(QueueError(format!("NATS get_stream({stream_name}) failed: {err}"))),
    };

    match stream.consumer_info(NATS_CONSUMER).await {
        Ok(info) => Ok(info.num_pending),
        Err(err) if matches!(err.kind(), ConsumerInfoErrorKind::JetStream(js_err) if js_err.error_code() == ErrorCode::CONSUMER_NOT_FOUND) => {
            Ok(0)
        }
        Err(err) => Err(QueueError(format!("NATS consumer_info({stream_name}/{NATS_CONSUMER}) failed: {err}"))),
    }
}

/// Matches `utopia_queue::nats::options` / `Broker\Nats::connectionOptions()`: user alone is a token.
fn nats_options(dsn: &Dsn) -> (async_nats::ConnectOptions, String) {
    let user = String::from_utf8_lossy(dsn.user().unwrap_or_default()).into_owned();
    let password = String::from_utf8_lossy(dsn.password().unwrap_or_default()).into_owned();
    let options = match (user.is_empty(), password.is_empty()) {
        (false, false) => async_nats::ConnectOptions::with_user_and_password(user, password),
        (false, true) => async_nats::ConnectOptions::with_token(user),
        _ => async_nats::ConnectOptions::new(),
    };
    (options, format!("nats://{}:{}", dsn.host(), dsn.port().unwrap_or(4222)))
}

#[cfg(test)]
mod tests {
    use super::{payload, work_stream};

    #[test]
    fn builds_php_compatible_stats_resources_payload() {
        assert_eq!(
            serde_json::to_string(&payload("661234567890abcdef12")).unwrap(),
            r#"{"project":{"$id":"661234567890abcdef12"},"gauges":[]}"#
        );
        assert_eq!(serde_json::to_string(&payload("console")).unwrap(), r#"{"project":{"$id":"console"},"gauges":[]}"#);
    }

    #[test]
    fn formats_jetstream_work_stream_like_broker_nats() {
        assert_eq!(work_stream("v1-stats-resources"), "Q_V1-STATS-RESOURCES");
        assert_eq!(work_stream("v1.stats.resources"), "Q_V1_STATS_RESOURCES");
    }
}
