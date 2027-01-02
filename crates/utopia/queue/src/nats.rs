//! A queue on NATS JetStream, as `Utopia\Queue\Broker\Nats` keeps it.

use std::time::{Duration, Instant};

use async_nats::HeaderMap;
use async_nats::jetstream::consumer::PullConsumer;
use async_nats::jetstream::context::{GetStreamError, GetStreamErrorKind, KeyValueError, PublishErrorKind};
use async_nats::jetstream::kv;
use async_nats::jetstream::message::{AckKind, PublishMessage};
use async_nats::jetstream::stream::StorageType;
use async_nats::jetstream::{self, Context, ErrorCode};
use bytes::Bytes;
use futures_util::StreamExt;
use tokio::sync::Mutex;
use utopia_dsn::Dsn;

use crate::adaptive::{HINT_IO_TIMEOUT, HINT_PUT_RETRY_BACKOFF, HINT_TTL, Hint};
use crate::consume::WAIT;
use crate::{Delivery, Envelope, Error, Provision, Pull, Receipt, Result, Worker};

/// Prefix for the JetStream KV bucket holding ephemeral adaptive warm-start hints, scoped by
/// replication factor (`utopia_queue_adaptive_r{replicas}`) so queues with different replica
/// counts do not collide on bucket configuration.
const HINT_BUCKET_PREFIX: &str = "utopia_queue_adaptive_r";

/// The durable consumer every worker on a queue shares (`Broker\Nats::CONSUMER_WORK`).
pub(crate) const CONSUMER: &str = "worker";
/// Consumer metadata `Broker\Nats` sets when it provisions one delivery past its budget.
pub(crate) const SPARE_DELIVERY: &str = "utopia_queue_spare_delivery";
pub(crate) const CONTENT_TYPE: &str = "Content-Type";
/// How long a receive's top-up waits for more than the server already has. It must wait some
/// time: a request without an expiry stays open while maxAckPending is reached, holding the
/// receive, and the message it already has, until another worker acknowledges one.
const TOP_UP: Duration = Duration::from_millis(10);
const WORK_SEQUENCE: &str = "Utopia-Queue-Work-Sequence";
const WORK_TIME: &str = "Utopia-Queue-Work-Time";

pub(crate) fn nats(error: impl Into<async_nats::Error>) -> Error {
    Error::Nats(error.into())
}

/// Cached JetStream KV handle for adaptive hints, backing off after permission/storage errors so
/// a misconfigured or least-privilege account does not hammer JetStream every 10 s.
enum HintStore {
    Uninit,
    Ready(Box<kv::Store>),
    RetryAfter(Instant),
}

pub(crate) struct Nats {
    js: Context,
    consumer: PullConsumer,
    dead_subject: String,
    hint_bucket: String,
    hint_key: String,
    replicas: usize,
    hint_store: Mutex<HintStore>,
    /// The delivery a rejection dead-letters on (`Broker\Nats`'s `maxDeliver`).
    max_deliver: u64,
    /// The extra delivery a message reaches only when every attempt before it died
    /// unacknowledged. It is dead-lettered on arrival.
    spare: u64,
    backoff: Vec<Duration>,
    pub(crate) ack_wait: Duration,
}

impl Nats {
    /// A JetStream context from the `nats://[user:password@]host[:port]?param=value` DSN
    /// `Broker\Nats` takes, and the queue its query provisions.
    pub(crate) async fn connect(dsn: &Dsn) -> Result<(Context, Provision)> {
        let provision = Provision::from_dsn(dsn)?;
        let (options, server) = options(dsn);
        let client = options.connect(server).await.map_err(nats)?;
        Ok((jetstream::new(client), provision))
    }

    pub(crate) async fn join(js: Context, queue: &str, provision: &Provision) -> Result<Self> {
        let consumer = Worker::provision(&js, queue, provision).await?;
        let key = token(queue).to_lowercase();
        Ok(Self {
            dead_subject: format!("q.{key}.dead"),
            hint_bucket: format!("{HINT_BUCKET_PREFIX}{}", provision.replicas),
            hint_key: key,
            replicas: provision.replicas,
            hint_store: Mutex::new(HintStore::Uninit),
            js,
            consumer,
            max_deliver: provision.max_deliver,
            spare: provision.max_deliver.saturating_add(1),
            backoff: provision.backoff.clone().unwrap_or_default(),
            ack_wait: provision.ack_wait,
        })
    }

    /// Up to `max`, waiting at most `expires` for the first; the rest are only what is already
    /// waiting, as in `Broker\Nats::pull()`'s top-up.
    pub(crate) async fn receive(&self, max: usize, expires: Duration) -> Result<Vec<Delivery>> {
        let mut deliveries = Vec::new();
        self.fetch(1, expires, &mut deliveries).await?;
        if max > 1 && !deliveries.is_empty() {
            self.fetch(max - 1, TOP_UP, &mut deliveries).await?;
        }
        Ok(deliveries)
    }

    /// Fetches up to `max`, waiting at most `expires` for the first. A fetch sends `no_wait`, but
    /// the server still waits out the expiry when nothing is waiting, and with none it holds the
    /// request until the consumer's maxAckPending has room.
    async fn fetch(&self, max: usize, expires: Duration, deliveries: &mut Vec<Delivery>) -> Result<()> {
        let mut batch = self.consumer.fetch().max_messages(max).expires(expires).messages().await.map_err(nats)?;
        while let Some(message) = batch.next().await {
            deliveries.extend(self.accept(message.map_err(nats)?).await?);
        }
        Ok(())
    }

    /// One pull request held open on the server for `room` messages, handing them over as they
    /// arrive, as NATS's Go `Consume` pulls. Parked (unreadable/spare) messages yield `Ok(None)`
    /// so `consume` still counts them against the pull's requested batch size.
    pub(crate) async fn pull(&self, room: usize) -> Result<Pull<'_>> {
        let batch = self.consumer.batch().max_messages(room).expires(WAIT).messages().await.map_err(nats)?;
        Ok(batch
            .then(move |message| async move {
                match message {
                    Ok(message) => self.accept(message).await,
                    Err(error) => Err(nats(error)),
                }
            })
            .boxed())
    }

    /// The delivery a message from the queue is, or none when no worker could read it or it is on
    /// its spare delivery: then it is dead-lettered, as `Broker\Nats` parks it.
    async fn accept(&self, message: jetstream::Message) -> Result<Option<Delivery>> {
        let delivered = delivered(&message)?;
        if delivered >= self.spare {
            self.park(&message).await?;
            return Ok(None);
        }
        match crate::json::read::<Envelope>(&message.payload) {
            Ok(envelope) => {
                let (attempts, is_last_attempt) = delivery_progress(delivered, self.max_deliver);
                Ok(Some(Delivery {
                    envelope,
                    attempts,
                    is_last_attempt,
                    max_attempts: Some(self.max_deliver),
                    size: message.payload.len(),
                    receipt: Receipt::Nats(message),
                    received: Instant::now(),
                }))
            }
            Err(_) => {
                self.park(&message).await?;
                Ok(None)
            }
        }
    }

    pub(crate) async fn commit(&self, message: jetstream::Message) -> Result<()> {
        message.double_ack().await.map_err(nats)
    }

    /// Back after the queue's backoff or, on its last attempt or when `terminal`, to the dead
    /// stream, where PHP's `retry()` can requeue it.
    pub(crate) async fn reject(&self, pid: &str, message: jetstream::Message, terminal: bool) -> Result<()> {
        let delivered = delivered(&message)?;

        if !terminal && delivered < self.max_deliver {
            // Broker\Nats::backoffFor(): the step for this delivery, the last one past the end.
            let step = delivered.min(self.backoff.len() as u64).saturating_sub(1) as usize;
            return message.ack_with(AckKind::Nak(self.backoff.get(step).copied())).await.map_err(nats);
        }

        let info = message.info().map_err(nats)?;
        let sequence = info.stream_sequence;
        let time = info.published.unix_timestamp_nanos().to_string();
        let id = format!("{pid}.dead.{sequence}");
        self.dead_letter(&id, sequence, &time, &message.payload).await?;
        message.ack_with(AckKind::Term).await.map_err(nats)
    }

    pub(crate) async fn extend(&self, message: &jetstream::Message) -> Result<()> {
        message.ack_with(AckKind::Progress).await.map_err(nats)
    }

    async fn hint_store(&self, create: bool) -> Option<kv::Store> {
        let mut guard = self.hint_store.lock().await;
        match &*guard {
            HintStore::Ready(store) => return Some((**store).clone()),
            HintStore::RetryAfter(until) if Instant::now() < *until => return None,
            HintStore::Uninit | HintStore::RetryAfter(_) => {}
        }
        // Enforce `HINT_IO_TIMEOUT` inside the lock so silent RBAC permission drops or slow
        // JetStream responses record `RetryAfter` rather than cancelling before backoff is stored.
        let looked_up = tokio::time::timeout(HINT_IO_TIMEOUT, self.js.get_key_value(&self.hint_bucket)).await;
        match looked_up {
            Ok(Ok(store)) => {
                *guard = HintStore::Ready(Box::new(store.clone()));
                Some(store)
            }
            Ok(Err(error)) if create && is_stream_not_found(&error) => {
                let config = kv::Config {
                    bucket: self.hint_bucket.clone(),
                    history: 1,
                    max_age: HINT_TTL,
                    // Match `provision.rs`: file storage works on file-only JetStream accounts.
                    storage: StorageType::File,
                    num_replicas: self.replicas,
                    ..Default::default()
                };
                match tokio::time::timeout(HINT_IO_TIMEOUT, self.js.create_key_value(config)).await {
                    Ok(Ok(store)) => {
                        *guard = HintStore::Ready(Box::new(store.clone()));
                        Some(store)
                    }
                    _ => match tokio::time::timeout(HINT_IO_TIMEOUT, self.js.get_key_value(&self.hint_bucket)).await {
                        Ok(Ok(store)) => {
                            *guard = HintStore::Ready(Box::new(store.clone()));
                            Some(store)
                        }
                        _ => {
                            *guard = HintStore::RetryAfter(Instant::now() + HINT_TTL);
                            None
                        }
                    },
                }
            }
            Ok(Err(error)) if is_stream_not_found(&error) => None,
            Ok(Err(_)) | Err(_) => {
                *guard = HintStore::RetryAfter(Instant::now() + HINT_TTL);
                None
            }
        }
    }

    /// Best-effort read of the queue's adaptive warm-start hint from JetStream KV.
    pub(crate) async fn load_hint(&self) -> Option<Hint> {
        let store = self.hint_store(false).await?;
        let bytes = tokio::time::timeout(HINT_IO_TIMEOUT, store.get(&self.hint_key)).await.ok()?.ok()??;
        serde_json::from_slice::<Hint>(&bytes).ok().filter(Hint::is_valid)
    }

    /// Best-effort write of the queue's adaptive warm-start hint to JetStream KV (creating the
    /// shared ephemeral bucket lazily on first write).
    pub(crate) async fn save_hint(&self, hint: Hint) {
        let Ok(payload) = serde_json::to_vec(&hint) else {
            return;
        };
        let Some(store) = self.hint_store(true).await else {
            return;
        };
        if !matches!(
            tokio::time::timeout(HINT_IO_TIMEOUT, store.put(&self.hint_key, Bytes::from(payload))).await,
            Ok(Ok(_))
        ) {
            // Short backoff after a transient `put()` failure (e.g. brief JetStream leader
            // election) without blacking out hints for the full 5-minute TTL.
            *self.hint_store.lock().await = HintStore::RetryAfter(Instant::now() + HINT_PUT_RETRY_BACKOFF);
        }
    }

    /// `Broker\Nats::park()`: the bytes as they arrived, on the shared dead subject.
    async fn park(&self, message: &jetstream::Message) -> Result<()> {
        let mut headers = HeaderMap::new();
        if let Some(content_type) = message.headers.as_ref().and_then(|headers| headers.get(CONTENT_TYPE)) {
            headers.insert(CONTENT_TYPE, content_type.as_str());
        }
        let publish = PublishMessage::build().payload(message.payload.clone()).headers(headers);
        self.js.send_publish(self.dead_subject.clone(), publish).await.map_err(nats)?.await.map_err(nats)?;
        message.ack_with(AckKind::Term).await.map_err(nats)
    }

    /// `Broker\Nats::deadLetter()`: one subject per dead letter, written once, so two workers
    /// dead-lettering the same delivery store one copy.
    async fn dead_letter(&self, id: &str, sequence: u64, time: &str, data: &Bytes) -> Result<()> {
        let mut key = Vec::with_capacity(id.len() + 1 + data.len());
        key.extend_from_slice(id.as_bytes());
        key.push(b'\n');
        key.extend_from_slice(data);
        let subject = format!("{}.{:032x}", self.dead_subject, xxhash_rust::xxh3::xxh3_128(&key));

        let mut headers = HeaderMap::new();
        headers.insert(WORK_SEQUENCE, sequence.to_string().as_str());
        headers.insert(WORK_TIME, time);
        let publish = PublishMessage::build()
            .payload(data.clone())
            .headers(headers)
            .message_id(id)
            .expected_last_subject_sequence(0);

        match self.js.send_publish(subject, publish).await.map_err(nats)?.await {
            Ok(_) => Ok(()),
            Err(error) if error.kind() == PublishErrorKind::WrongLastSequence => Ok(()),
            Err(error) => Err(nats(error)),
        }
    }
}

/// The client options and server a `nats://[user:password@]host[:port]` DSN names, as
/// `Broker\Nats::connectionOptions()` reads them: a user alone is a token.
pub(crate) fn options(dsn: &Dsn) -> (async_nats::ConnectOptions, String) {
    let user = String::from_utf8_lossy(dsn.user().unwrap_or_default()).into_owned();
    let password = String::from_utf8_lossy(dsn.password().unwrap_or_default()).into_owned();
    let options = match (user.is_empty(), password.is_empty()) {
        (false, false) => async_nats::ConnectOptions::with_user_and_password(user, password),
        (false, true) => async_nats::ConnectOptions::with_token(user),
        _ => async_nats::ConnectOptions::new(),
    };
    (options, format!("nats://{}:{}", dsn.host(), dsn.port().unwrap_or(4222)))
}

/// Which delivery this is, counting from 1.
fn delivered(message: &jetstream::Message) -> Result<u64> {
    Ok(message.info().map_err(nats)?.delivered.max(1).unsigned_abs())
}

fn is_stream_not_found(error: &KeyValueError) -> bool {
    std::error::Error::source(error).and_then(|source| source.downcast_ref::<GetStreamError>()).is_some_and(
        |err| matches!(err.kind(), GetStreamErrorKind::JetStream(js) if js.error_code() == ErrorCode::STREAM_NOT_FOUND),
    )
}

/// Maps JetStream's 1-based delivery count and configured `max_deliver` into `(attempts, is_last_attempt)`.
fn delivery_progress(delivered: u64, max_deliver: u64) -> (u64, bool) {
    (delivered.saturating_sub(1), delivered >= max_deliver)
}

/// A queue name as one stream or subject token: anything outside A-Z, a-z, 0-9, `_` and `-`
/// becomes `_` (`Broker\Nats::streamToken()` and `subjectToken()`, before their case change).
pub(crate) fn token(name: &str) -> String {
    // Byte by byte, as PHP's preg_replace() without /u: `é` is two bytes, so two underscores.
    name.bytes().map(|b| if b.is_ascii_alphanumeric() || b == b'_' || b == b'-' { b as char } else { '_' }).collect()
}

/// Whether the stream and subject keep `name` as it is, so that no other such name shares them.
pub(crate) fn distinct(name: &str) -> bool {
    name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::{delivery_progress, distinct, token};

    #[test]
    fn names_the_stream_and_subject_as_broker_nats_does() {
        assert_eq!(format!("Q_{}", token("v1-analytics").to_uppercase()), "Q_V1-ANALYTICS");
        assert_eq!(format!("q.{}.dead", token("v1.mails").to_lowercase()), "q.v1_mails.dead");
        assert!(distinct("v1-mails") && !distinct("v1.mails") && !distinct("v1-Mails"));
        assert_eq!(token("café"), "caf__", "one underscore per byte, as preg_replace() without /u");
    }

    #[test]
    fn maps_jetstream_delivery_count_to_attempts_and_last_attempt() {
        assert_eq!(delivery_progress(1, 3), (0, false));
        assert_eq!(delivery_progress(2, 3), (1, false));
        assert_eq!(delivery_progress(3, 3), (2, true));
        assert_eq!(delivery_progress(4, 3), (3, true));
        assert_eq!(delivery_progress(1, 1), (0, true));
    }
}
