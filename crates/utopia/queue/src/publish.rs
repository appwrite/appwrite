//! [`Publisher`]: enqueues messages onto the queues the PHP and Rust workers consume, as
//! `Broker\Nats::publish()` and `Broker\Redis::enqueue()` write them with the JSON codec.
//!
//! A message is the envelope `{pid, queue, timestamp, payload}` the PHP brokers write, encoded as
//! JSON by serde_json. PHP's consumers only decode it, so it decodes to what PHP's encoder would
//! have written, though not always to the same bytes: PHP escapes `/` and non-ASCII characters,
//! writes `1.0` as `1` and has no empty object, all of which `json_decode()` reads alike.
//!
//! On NATS JetStream a message goes to the work subject `q.<name>.normal` with two headers:
//! `Content-Type: application/json`, as `Broker\Nats` names its codec, and `Nats-Msg-Id` set to
//! the envelope's `pid`, so a republish inside the stream's duplicate window is stored once. The
//! publish waits for the stream's acknowledgement, and is repeated on `Broker\Nats`'s schedule
//! while the failure says the server could not take it yet (no stream leader, a lost connection,
//! an acknowledgement that never came) rather than that it refused it.
//!
//! On Redis a message is pushed onto `utopia-queue.queue.<name>`.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use async_nats::HeaderMap;
use async_nats::jetstream::context::{GetStreamErrorKind, PublishErrorKind};
use async_nats::jetstream::{Context, ErrorCode};
use redis::aio::ConnectionManager;
use serde_json::Value;
use utopia_dsn::Dsn;

use crate::nats::{CONTENT_TYPE, nats, token};
use crate::provision::{IDENTITY, NAMESPACE};
use crate::{Error, Provision, Result, Worker};

/// `Codec\Json::contentType()`.
pub const JSON: &str = "application/json";
const MESSAGE_ID: &str = "Nats-Msg-Id";

/// `Broker\Nats::PUBLISH_RETRY_DELAYS`: the wait before each republish.
const RETRY_DELAYS: [Duration; 4] =
    [Duration::ZERO, Duration::from_millis(250), Duration::from_secs(1), Duration::from_secs(2)];
/// `Broker\Nats::PUBLISH_RETRY_BUDGET`: no republish starts after this.
const RETRY_BUDGET: Duration = Duration::from_secs(10);

/// Publishes to one queue connection: a `nats://` or `redis://` DSN, as the PHP producers'
/// `publisher_<name>` pools take it.
pub struct Publisher {
    broker: Broker,
}

#[expect(clippy::large_enum_variant, reason = "one per connection")]
enum Broker {
    Nats(Nats),
    Redis(ConnectionManager),
}

struct Nats {
    js: Context,
    /// The DSN's stream configuration, for a queue whose stream does not exist yet.
    provision: Provision,
    /// The queue identity each stream was read once and found to belong to
    /// (`Broker\Nats::$ownedStreams`).
    owned: Mutex<HashMap<String, String>>,
    duplicates: AtomicU64,
}

impl Publisher {
    /// A publisher on the queue connection `dsn`.
    ///
    /// - `nats://[user:password@]host[:port]?param=value`: the query is the stream configuration
    ///   ([`Provision`]), used only to create a stream that is missing. The client connects in the
    ///   background and reconnects by itself, as a PHP publisher connects on first use: a server
    ///   that is down at start fails publishes, not the caller's start.
    /// - `redis://[user:password@]host[:port]`.
    pub async fn connect(dsn: &str) -> Result<Self> {
        let parsed = Dsn::parse(dsn).map_err(|error| Error::Dsn(error.to_string()))?;
        match parsed.scheme() {
            "nats" => {
                let provision = Provision::from_dsn(&parsed)?;
                let (options, server) = crate::nats::options(&parsed);
                let client = options.retry_on_initial_connect().connect(server).await.map_err(nats)?;
                Ok(Self::nats(async_nats::jetstream::new(client), provision))
            }
            "redis" => {
                let client = redis::Client::open(dsn)?;
                Ok(Self { broker: Broker::Redis(client.get_connection_manager().await?) })
            }
            scheme => Err(Error::Dsn(format!("expected the nats or redis scheme, got {scheme}"))),
        }
    }

    /// A publisher on an existing JetStream context. A missing stream is created as `provision`
    /// describes it.
    pub fn nats(js: Context, provision: Provision) -> Self {
        Self { broker: Broker::Nats(Nats { js, provision, owned: Mutex::default(), duplicates: AtomicU64::new(0) }) }
    }

    /// `publish(new Queue($queue), $payload)`: enqueues one message and returns its `pid`.
    ///
    /// The payload is a PHP array: a JSON object or list.
    pub async fn publish(&self, queue: &str, payload: &Value) -> Result<String> {
        let pid = crate::id::uniqid();
        self.send(queue, now(), vec![(pid.clone(), payload)]).await?;
        Ok(pid)
    }

    /// [`publish`](Self::publish) under an id the caller chose, as `Broker\Nats`'s `messageId`
    /// closure sets one. The id is the message's `pid`, which every delivery and requeue of it
    /// keeps, so a consumer can store it once; on NATS it is also `Nats-Msg-Id`, so publishing it
    /// again inside the stream's duplicate window stores one copy. Make it name the work, never
    /// the clock.
    ///
    /// Refused if empty or holding CR, LF or NUL: it goes out as a header.
    pub async fn publish_with_id(&self, queue: &str, id: &str, payload: &Value) -> Result<()> {
        valid(id)?;
        self.send(queue, now(), vec![(id.to_owned(), payload)]).await
    }

    /// `publishMany()`: enqueues every payload in one round trip, each under its own `pid`.
    pub async fn publish_many(&self, queue: &str, payloads: &[Value]) -> Result<Vec<String>> {
        let messages: Vec<(String, &Value)> = payloads.iter().map(|payload| (crate::id::uniqid(), payload)).collect();
        let pids = messages.iter().map(|(pid, _)| pid.clone()).collect();
        self.send(queue, now(), messages).await?;
        Ok(pids)
    }

    /// [`publish_many`](Self::publish_many) with each message under the id the caller chose, as in
    /// [`publish_with_id`](Self::publish_with_id).
    pub async fn publish_many_with_ids(&self, queue: &str, messages: &[(&str, &Value)]) -> Result<()> {
        for (id, _) in messages {
            valid(id)?;
        }
        let messages = messages.iter().map(|(id, payload)| ((*id).to_owned(), *payload)).collect();
        self.send(queue, now(), messages).await
    }

    /// Encodes every message, then enqueues them in one round trip.
    async fn send(&self, queue: &str, timestamp: i64, messages: Vec<(String, &Value)>) -> Result<()> {
        let mut encoded = Vec::with_capacity(messages.len());
        for (pid, payload) in messages {
            let data = encode(queue, payload, timestamp, &pid)?;
            encoded.push((pid, data));
        }
        if encoded.is_empty() {
            return Ok(());
        }
        match &self.broker {
            Broker::Nats(broker) => broker.publish(queue, encoded).await,
            Broker::Redis(redis) => {
                let mut redis = redis.clone();
                let mut push = redis::cmd("LPUSH");
                push.arg(format!("{NAMESPACE}.queue.{queue}"));
                for (_, data) in encoded {
                    push.arg(data);
                }
                push.exec_async(&mut redis).await?;
                Ok(())
            }
        }
    }

    /// Publishes the stream stored as duplicates of an id it already held (`duplicates()`): a
    /// retry that collapsed rather than delivering twice.
    pub fn duplicates(&self) -> u64 {
        match &self.broker {
            Broker::Nats(broker) => broker.duplicates.load(Ordering::Relaxed),
            Broker::Redis(_) => 0,
        }
    }
}

/// Why a publish failed, and whether another attempt can succeed.
enum Attempt {
    /// No stream answered: one is missing, or electing a leader.
    NoResponders(Error),
    /// The connection was lost, or the acknowledgement never came.
    Lost(Error),
    /// Refused: it would be refused identically again.
    Refused(Error),
}

impl Nats {
    /// `publishEnvelope()` and `publishMany()`: every message is sent before any acknowledgement
    /// is read, and the whole batch is republished while the failure is one worth waiting out.
    async fn publish(&self, queue: &str, messages: Vec<(String, Vec<u8>)>) -> Result<()> {
        let subject = format!("q.{}.normal", token(queue).to_lowercase());
        self.guard(queue).await?;
        let messages: Vec<(String, bytes::Bytes)> =
            messages.into_iter().map(|(pid, data)| (pid, data.into())).collect();
        let deadline = Instant::now() + RETRY_BUDGET;
        let mut provisioned = false;
        let mut republishes = 0;
        loop {
            let error = match self.attempt(&subject, &messages).await {
                Ok(()) => return Ok(()),
                // provisioningIfAbsent(): only a stream known to be absent is created, once.
                Err(Attempt::NoResponders(error)) if !provisioned && self.absent(queue).await => {
                    provisioned = true;
                    Worker::provision(&self.js, queue, &self.provision).await?;
                    match self.attempt(&subject, &messages).await {
                        Ok(()) => return Ok(()),
                        Err(Attempt::Refused(error)) => return Err(error),
                        Err(Attempt::NoResponders(_) | Attempt::Lost(_)) => error,
                    }
                }
                Err(Attempt::NoResponders(error) | Attempt::Lost(error)) => error,
                Err(Attempt::Refused(error)) => return Err(error),
            };
            let Some(delay) = RETRY_DELAYS.get(republishes).copied() else { return Err(error) };
            if Instant::now() + delay >= deadline {
                return Err(error);
            }
            republishes += 1;
            tokio::time::sleep(delay).await;
        }
    }

    async fn attempt(&self, subject: &str, messages: &[(String, bytes::Bytes)]) -> std::result::Result<(), Attempt> {
        let mut acks = Vec::with_capacity(messages.len());
        for (pid, data) in messages {
            // A fresh map per message, as contentTypeHeader() makes one: the id is per message.
            let mut headers = HeaderMap::new();
            headers.insert(CONTENT_TYPE, JSON);
            headers.insert(MESSAGE_ID, pid.as_str());
            acks.push(self.js.publish_with_headers(subject.to_owned(), headers, data.clone()).await.map_err(attempt)?);
        }
        for ack in acks {
            if ack.await.map_err(attempt)?.duplicate {
                self.duplicates.fetch_add(1, Ordering::Relaxed);
            }
        }
        Ok(())
    }

    /// `streamIsAbsent()`: only JetStream's "stream not found" says absent. A stream electing a
    /// leader, or a read that timed out, is not.
    async fn absent(&self, queue: &str) -> bool {
        match self.js.get_stream(work_stream(queue)).await {
            Ok(_) => false,
            Err(error) => matches!(
                error.kind(),
                GetStreamErrorKind::JetStream(e) if e.error_code() == ErrorCode::STREAM_NOT_FOUND
            ),
        }
    }

    /// `guardOnce()`: refuses to publish into a stream another queue owns, at the cost of one
    /// read per queue per process. Only a stream confirmed to be this queue's own is remembered,
    /// under the queue's identity, so a second queue whose name maps to the same stream is still
    /// checked. An absent stream is created by [`Worker::provision`], which runs the same check.
    /// A read that fails otherwise fails the publish, as `guardStreamName()` rethrows it.
    async fn guard(&self, queue: &str) -> Result<()> {
        let stream = work_stream(queue);
        let identity = identity(queue);
        if self.owned.lock().unwrap_or_else(|e| e.into_inner()).get(&stream) == Some(&identity) {
            return Ok(());
        }
        let owner = match self.js.get_stream(&stream).await {
            Ok(mut found) => found.info().await.map_err(nats)?.config.metadata.get(IDENTITY).cloned(),
            Err(error) if matches!(error.kind(), GetStreamErrorKind::JetStream(e) if e.error_code() == ErrorCode::STREAM_NOT_FOUND) =>
            {
                return Ok(());
            }
            Err(error) => return Err(nats(error)),
        };
        match owner {
            Some(owner) if owner == identity => {
                self.owned.lock().unwrap_or_else(|e| e.into_inner()).insert(stream, identity);
                Ok(())
            }
            Some(owner) => Err(Error::Dsn(format!(
                "NATS stream \"{stream}\" already belongs to queue \"{owner}\", not \"{identity}\"; rename one queue"
            ))),
            // A stream with no owner recorded is published to, and read again next time.
            None => Ok(()),
        }
    }
}

fn attempt(error: async_nats::jetstream::context::PublishError) -> Attempt {
    match error.kind() {
        // async-nats reports a 503 No Responders as StreamNotFound.
        PublishErrorKind::StreamNotFound => Attempt::NoResponders(nats(error)),
        PublishErrorKind::TimedOut | PublishErrorKind::BrokenPipe => Attempt::Lost(nats(error)),
        _ => Attempt::Refused(nats(error)),
    }
}

fn work_stream(queue: &str) -> String {
    format!("Q_{}", token(queue).to_uppercase())
}

/// `Broker\Nats::identity()`: the namespace, length-prefixed, and the name.
pub(crate) fn identity(queue: &str) -> String {
    format!("{}:{NAMESPACE}:{queue}", NAMESPACE.len())
}

/// The envelope `Broker\Nats` and `Broker\Redis` write, `{pid, queue, timestamp, payload}`, as
/// JSON.
pub fn encode(queue: &str, payload: &Value, timestamp: i64, pid: &str) -> Result<Vec<u8>> {
    // `new Queue('')` throws, as does a name PHP reads as empty.
    if queue.is_empty() || queue == "0" {
        return Err(Error::Payload("Cannot create queue with empty name.".to_owned()));
    }
    if !(payload.is_object() || payload.is_array()) {
        return Err(Error::Payload(format!("A payload must be an array, {payload} given")));
    }
    let envelope = serde_json::json!({ "pid": pid, "queue": queue, "timestamp": timestamp, "payload": payload });
    serde_json::to_vec(&envelope).map_err(|error| Error::Payload(error.to_string()))
}

/// `Broker\Nats::messageId()`'s check: the id is a header, and a CR or LF in one would end the
/// header block and forge what follows.
fn valid(id: &str) -> Result<()> {
    if id.is_empty() || id.bytes().any(|b| matches!(b, b'\r' | b'\n' | 0)) {
        return Err(Error::Payload("A message id must be a non-empty string free of CR, LF and NUL".to_owned()));
    }
    Ok(())
}

/// `time()`.
fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_stream_and_identity_as_broker_nats_does() {
        assert_eq!(work_stream("v1-stats-usage"), "Q_V1-STATS-USAGE");
        assert_eq!(identity("v1-stats-usage"), "12:utopia-queue:v1-stats-usage");
    }

    #[test]
    fn refuses_an_empty_queue_and_a_payload_that_is_not_an_array() {
        assert!(matches!(encode("", &serde_json::json!({}), 1, "x"), Err(Error::Payload(_))));
        assert!(matches!(encode("0", &serde_json::json!({}), 1, "x"), Err(Error::Payload(_))));
        let Err(Error::Payload(message)) = encode("q", &serde_json::json!(1), 1, "x") else {
            panic!("a scalar payload was accepted")
        };
        assert_eq!(message, "A payload must be an array, 1 given");
    }

    #[test]
    fn refuses_an_id_that_would_break_out_of_its_header() {
        for id in ["", "a\r\nX: y", "a\nb", "a\0b"] {
            assert!(matches!(valid(id), Err(Error::Payload(_))), "{id:?}");
        }
        assert!(valid("event-01a2.42").is_ok());
    }
}
