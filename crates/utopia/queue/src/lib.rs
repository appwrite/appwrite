//! Queue workers and publishers on NATS JetStream and Redis.
//!
//! [`Worker`] takes messages from a queue and settles each one by what its handler returned:
//! committed, rejected or dead-lettered. Several workers, on several hosts, can take messages
//! from the same queue at the same time. [`Publisher`] enqueues messages onto a queue.
//!
//! On NATS JetStream:
//!
//! - [`Worker::connect`] provisions the queue before it consumes: the `Q_<NAME>` work stream,
//!   the `Q_<NAME>_DEAD` dead stream and the `worker` durable consumer, from the DSN's query
//!   ([`Provision`]).
//! - Messages are a JSON envelope: `pid`, `queue`, `timestamp` and `payload`.
//! - A message that fails on its last attempt, or fails for good, is dead-lettered to the dead
//!   stream, where it waits to be requeued.
//! - A message whose every delivery died unacknowledged reaches one spare delivery past its
//!   last attempt, and [`Worker::receive`] dead-letters it on arrival.
//!
//! On Redis, Lua scripts on the queue's lists and keys reserve, claim, heartbeat and settle a
//! message, so each step is atomic. Messages are the same JSON envelope. A rejected message
//! waits on the failed list, and nothing runs it again until it is requeued from there. Once a
//! minute, one worker on the queue recovers what crashed workers stranded.
//!
//! # PHP
//!
//! This crate replaces the NATS and Redis brokers of [utopia-php/queue].
//!
//! [`Worker`] consumes a queue on NATS JetStream the way `Utopia\Queue\Broker\Nats` does, or on
//! Redis the way `Utopia\Queue\Broker\Redis` does, so a Rust worker and PHP workers can take
//! messages from the same queue at the same time, and a queue can move to Rust one replica at a
//! time. [`Publisher`] enqueues onto those queues what the PHP brokers enqueue, so a PHP worker
//! cannot tell a Rust producer from a PHP one. PHP has no batch handler: a job there is one
//! message.
//!
//! On NATS JetStream:
//!
//! - It provisions the queue as `Broker\Nats` does on a worker's first receive, from the same
//!   DSN query, read as `Broker\Nats::fromDSN()` reads it. Given the same DSN, a Rust worker and
//!   a PHP one write the same configuration, so a DSN change reaches the queue when either
//!   restarts.
//! - Messages are the JSON envelope `Broker\Nats` writes.
//! - What `Broker\Nats` dead-letters, this dead-letters to the same subjects with the same
//!   headers, so PHP's `retry()` and failed counts see it, and `retry()` requeues it.
//! - What stays with the PHP workers sharing the queue: the max-deliveries advisory and `reap()`.
//!   Both only matter for a message whose every delivery died unacknowledged, which
//!   [`Worker::receive`] dead-letters itself on its spare delivery.
//!
//! On Redis, it runs `Broker\Redis`'s own Lua scripts on its lists and keys, so a message is
//! reserved, claimed, heartbeated and settled exactly as a PHP worker would. Messages are the
//! JSON envelope `Broker\Redis` writes with its default codec. A rejected message waits on the
//! failed list for PHP's `retry()`, as it does from a PHP worker, and the once-a-minute recovery
//! is what `Broker\Redis::maintain()` does.
//!
//! [utopia-php/queue]: https://github.com/utopia-php/queue

mod adaptive;
mod batch;
mod consume;
mod id;
pub mod json;
mod metrics;
mod nats;
mod provision;
mod publish;
mod redis;

use std::pin::Pin;
use std::time::{Duration, Instant};

use async_nats::jetstream::{self, Context};
use futures_util::FutureExt;
use futures_util::future::{Fuse, FusedFuture};
use futures_util::stream::BoxStream;
use serde::Deserialize;
use utopia_dsn::Dsn;

/// How long [`Worker::run`] and [`Worker::run_batch`] pause after a broker pull fails before
/// retrying. The client reconnects by itself; this keeps a dead server from spinning.
pub(crate) const RETRY_WAIT: Duration = Duration::from_secs(1);

/// Runs `step` repeatedly until `stop` completes, reporting each `Err` to `on_error` and pausing
/// `wait` between failures (exiting immediately if `stop` completes during a failed run or the
/// pause).
pub(crate) async fn retry_until<S: Future>(
    stop: S,
    wait: Duration,
    mut on_error: impl FnMut(Error),
    mut step: impl AsyncFnMut(Pin<&mut Fuse<S>>) -> Result<()>,
) {
    let mut stop = std::pin::pin!(stop.fuse());
    while !stop.is_terminated() {
        match step(stop.as_mut()).await {
            Ok(()) => break,
            Err(error) => {
                on_error(error);
                if stop.is_terminated() {
                    break;
                }
                tokio::select! {
                    _ = stop.as_mut() => break,
                    _ = tokio::time::sleep(wait) => {}
                }
            }
        }
    }
}

/// Installs the process shutdown signal handlers (`SIGTERM` on Unix and `SIGINT` / Ctrl-C) and
/// returns a future that completes when either signal arrives.
///
/// Must be called inside a Tokio runtime. The `SIGTERM` handler is registered before this function
/// returns so a signal sent right after startup is not missed; awaiting the returned future waits
/// for the signal.
#[cfg(feature = "signal")]
pub fn shutdown() -> std::io::Result<impl Future<Output = ()>> {
    #[cfg(unix)]
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    Ok(async move {
        #[cfg(unix)]
        tokio::select! {
            _ = terminate.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
        }
        #[cfg(not(unix))]
        let _ = tokio::signal::ctrl_c().await;
    })
}

pub use crate::adaptive::{Concurrency, Prefetch};
pub use crate::batch::{Batch, Batches, Flushed};
pub use crate::consume::{Consume, Failure};
use crate::metrics::Metrics;
pub use crate::provision::Provision;
pub use crate::publish::{Publisher, encode};

/// `ErrMaxMsgs` and `ErrMaxBytes` of nats-server's store.
const FULL: [&str; 2] = ["maximum messages exceeded", "maximum bytes exceeded"];

#[derive(Debug)]
pub enum Error {
    Dsn(String),
    Nats(async_nats::Error),
    Redis(::redis::RedisError),
    /// A message that cannot be enqueued: no queue name, or a payload that is not an array.
    Payload(String),
    /// The delivery is no longer this worker's: its claim was recovered while it ran.
    Lost,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Dsn(message) => write!(f, "invalid queue DSN: {message}"),
            Error::Nats(error) => write!(f, "NATS: {error}"),
            Error::Redis(error) => write!(f, "Redis: {error}"),
            Error::Payload(message) => f.write_str(message),
            Error::Lost => f.write_str("the queue delivery is no longer owned by this worker"),
        }
    }
}

impl Error {
    /// JetStream's words for a message its stream has no room for. The same error code carries
    /// any other failure of its store, whose text may name a file: those are not a full stream.
    pub fn full(&self) -> Option<&'static str> {
        let Error::Nats(error) = self else { return None };
        std::error::Error::source(&**error)
            .and_then(|source| source.downcast_ref::<async_nats::jetstream::Error>())
            .filter(|error| error.error_code() == async_nats::jetstream::ErrorCode::STREAM_STORE_FAILED)
            .and_then(|error| serde_json::to_value(error).ok())
            .and_then(|error| FULL.into_iter().find(|text| error["description"] == *text))
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            // Display already prints the wrapped error, so skip its immediate message and any
            // source that repeats it (e.g. redis::RedisError's IO wrapper), returning the first
            // deeper cause that adds new context.
            Error::Nats(error) => distinct_source(&**error),
            Error::Redis(error) => distinct_source(error),
            Error::Dsn(_) | Error::Payload(_) | Error::Lost => None,
        }
    }
}

fn distinct_source<'a>(error: &'a (dyn std::error::Error + 'static)) -> Option<&'a (dyn std::error::Error + 'static)> {
    let message = error.to_string();
    let mut source = error.source();
    while let Some(inner) = source {
        if inner.to_string() != message {
            return Some(inner);
        }
        source = inner.source();
    }
    None
}

impl From<::redis::RedisError> for Error {
    fn from(error: ::redis::RedisError) -> Self {
        Error::Redis(error)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// A message as `Broker\Nats` and `Broker\Redis` enqueue it.
#[derive(Debug, Clone, Deserialize)]
pub struct Envelope {
    pub pid: String,
    pub queue: String,
    pub timestamp: i64,
    #[serde(default, deserialize_with = "json::value")]
    pub payload: serde_json::Value,
}

/// A message taken from the queue, held until it is committed or rejected.
///
/// Dropping one without either leaves it to come back once the queue's ack wait passes on NATS,
/// or once its claim lapses and a sweep recovers it on Redis.
pub struct Delivery {
    pub envelope: Envelope,
    /// Deliveries before this one, as `Utopia\Queue\Message::getAttempts()` counts them.
    pub attempts: u64,
    /// Whether rejecting this delivery sends it to the dead stream (NATS `delivered >= maxDeliver`,
    /// always `false` on Redis), as `Utopia\Queue\Message::isLastAttempt()` reports it.
    pub is_last_attempt: bool,
    /// Deliveries a rejected message gets, or `None` where the broker redelivers none by itself (Redis), as
    /// `Utopia\Queue\Message::getMaxAttempts()` reports them.
    pub max_attempts: Option<u64>,
    /// The message's size as it arrived.
    size: usize,
    receipt: Receipt,
    received: Instant,
}

/// What settles a delivery with the broker it came from.
#[expect(
    clippy::large_enum_variant,
    reason = "a delivery held a JetStream message before Redis; boxing it would allocate once per message"
)]
enum Receipt {
    Nats(jetstream::Message),
    /// The token `Broker\Redis` claims a message under.
    Redis(String),
    #[cfg(test)]
    Memory(usize),
}

#[expect(clippy::large_enum_variant, reason = "one per worker")]
enum Broker {
    Nats(nats::Nats),
    Redis(redis::Redis),
    #[cfg(test)]
    Memory(tests::MemoryBroker),
}

/// Messages from one request, handed over as they arrive (`Ok(None)` marks a broker delivery
/// that was parked as unreadable or on its spare delivery, still counting against the pull).
pub(crate) type Pull<'a> = BoxStream<'a, Result<Option<Delivery>>>;

pub struct Worker {
    broker: Broker,
    metrics: Metrics,
}

impl Worker {
    /// Connect with the queue's DSN and join `queue`.
    ///
    /// - `nats://[user:password@]host[:port]?param=value`, as `Broker\Nats` takes it: `queue` is
    ///   provisioned from the query ([`Provision`]).
    /// - `redis://[user:password@]host[:port]`, the server `Broker\Redis` connects to: lists need
    ///   no provisioning.
    pub async fn connect(dsn: &str, queue: &str) -> Result<Self> {
        let parsed = Dsn::parse(dsn).map_err(|error| Error::Dsn(error.to_string()))?;
        match parsed.scheme() {
            "nats" => {
                let (js, provision) = nats::Nats::connect(&parsed).await?;
                Self::join(js, queue, &provision).await
            }
            "redis" => Ok(Self::new(Broker::Redis(redis::Redis::connect(dsn, queue).await?), queue)),
            scheme => Err(Error::Dsn(format!("expected the nats or redis scheme, got {scheme}"))),
        }
    }

    /// Provision `queue` as `provision` describes it and join it, on an existing JetStream
    /// context.
    pub async fn join(js: Context, queue: &str, provision: &Provision) -> Result<Self> {
        Ok(Self::new(Broker::Nats(nats::Nats::join(js, queue, provision).await?), queue))
    }

    fn new(broker: Broker, queue: &str) -> Self {
        // The global provider as it is now: one installed after a worker joins is not picked up.
        Self { broker, metrics: Metrics::new(&opentelemetry::global::meter("utopia-queue"), queue) }
    }

    /// Up to `max` messages, waiting at most `expires` for the first.
    ///
    /// The rest are only what is already waiting, as in `Broker\Nats::pull()`'s top-up and
    /// `Broker\Redis::receive()`: a receive never waits for a batch to fill.
    ///
    /// A message no worker could read is set aside here and not returned, as the PHP brokers
    /// park it: on NATS to the dead stream, as is one on its spare delivery, and on Redis to the
    /// poison list.
    pub async fn receive(&self, max: usize, expires: Duration) -> Result<Vec<Delivery>> {
        let mut deliveries = match &self.broker {
            Broker::Nats(nats) => nats.receive(max, expires).await?,
            Broker::Redis(redis) => redis.receive(max, expires).await?,
            #[cfg(test)]
            Broker::Memory(_) => unimplemented!("memory broker is used via consume"),
        };
        // The work starts when the caller has the batch, as PHP's starts when its job callback
        // runs.
        let now = Instant::now();
        for delivery in &mut deliveries {
            delivery.received = now;
            self.metrics.received(delivery.envelope.timestamp, delivery.size);
        }
        Ok(deliveries)
    }

    /// One request for up to `room` messages, open for at most `consume::WAIT`.
    pub(crate) async fn pull(&self, room: usize) -> Result<Pull<'_>> {
        match &self.broker {
            Broker::Nats(nats) => nats.pull(room).await,
            Broker::Redis(redis) => Ok(redis.pull(room)),
            #[cfg(test)]
            Broker::Memory(memory) => Ok(memory.pull(room)),
        }
    }

    /// How often a held message is extended: a third of the time it is held for without one, so
    /// two beats can be missed.
    pub(crate) fn beat(&self) -> Duration {
        match &self.broker {
            Broker::Nats(nats) => nats.ack_wait / 3,
            Broker::Redis(_) => redis::CLAIM_TTL / 3,
            #[cfg(test)]
            Broker::Memory(memory) => memory.beat,
        }
    }

    /// The message is done with.
    pub async fn commit(&self, delivery: Delivery) -> Result<()> {
        self.metrics.settled(delivery.received);
        match (&self.broker, delivery.receipt) {
            (Broker::Nats(nats), Receipt::Nats(message)) => nats.commit(message).await,
            (Broker::Redis(redis), Receipt::Redis(token)) => {
                redis.settle(&delivery.envelope.pid, &token, redis::Settle::Commit).await
            }
            #[cfg(test)]
            (Broker::Memory(memory), Receipt::Memory(id)) => {
                memory.commit(id);
                Ok(())
            }
            _ => unreachable!("a delivery is settled by the worker that received it"),
        }
    }

    /// The message failed.
    ///
    /// On NATS it comes back after the queue's backoff or, on its last attempt or when
    /// `terminal`, goes to the dead stream, where PHP's `retry()` can requeue it. On Redis it
    /// goes to the failed list, `terminal` or not, as `Broker\Redis` puts it there, and nothing
    /// runs it again until PHP's `retry()` sweeps that list.
    pub async fn reject(&self, delivery: Delivery, terminal: bool) -> Result<()> {
        self.metrics.settled(delivery.received);
        match (&self.broker, delivery.receipt) {
            (Broker::Nats(nats), Receipt::Nats(message)) => {
                nats.reject(&delivery.envelope.pid, message, terminal).await
            }
            (Broker::Redis(redis), Receipt::Redis(token)) => {
                redis.settle(&delivery.envelope.pid, &token, redis::Settle::Reject).await
            }
            #[cfg(test)]
            (Broker::Memory(memory), Receipt::Memory(id)) => {
                memory.reject(id, terminal);
                Ok(())
            }
            _ => unreachable!("a delivery is settled by the worker that received it"),
        }
    }

    /// Keep a message that is still being worked on from going back to another worker.
    pub async fn extend(&self, delivery: &Delivery) -> Result<()> {
        match (&self.broker, &delivery.receipt) {
            (Broker::Nats(nats), Receipt::Nats(message)) => nats.extend(message).await,
            (Broker::Redis(redis), Receipt::Redis(token)) => redis.extend(&delivery.envelope.pid, token).await,
            #[cfg(test)]
            (Broker::Memory(memory), Receipt::Memory(id)) => {
                memory.extend(*id);
                Ok(())
            }
            _ => unreachable!("a delivery is extended by the worker that received it"),
        }
    }

    /// Maximum messages one broker pull can return, so `consume` does not ask for more than the
    /// broker can deliver (preventing `received < requested` false-quiet signals on Redis).
    pub(crate) fn max_pull_room(&self) -> usize {
        match &self.broker {
            Broker::Redis(_) => redis::REAP_LIMIT,
            Broker::Nats(_) => usize::MAX,
            #[cfg(test)]
            Broker::Memory(_) => usize::MAX,
        }
    }

    /// Best-effort read of the queue's adaptive warm-start hint (each broker enforces
    /// `HINT_IO_TIMEOUT` internally so timeouts update backoff state cleanly).
    pub(crate) async fn load_hint(&self) -> Option<crate::adaptive::Hint> {
        match &self.broker {
            Broker::Nats(nats) => nats.load_hint().await,
            Broker::Redis(redis) => redis.load_hint().await,
            #[cfg(test)]
            Broker::Memory(memory) => memory.load_hint(),
        }
    }

    /// Best-effort write of the queue's adaptive warm-start hint (each broker enforces
    /// `HINT_IO_TIMEOUT` internally so timeouts update backoff state cleanly).
    pub(crate) async fn save_hint(&self, hint: crate::adaptive::Hint) {
        match &self.broker {
            Broker::Nats(nats) => nats.save_hint(hint).await,
            Broker::Redis(redis) => redis.save_hint(hint).await,
            #[cfg(test)]
            Broker::Memory(memory) => memory.save_hint(hint),
        }
    }

    /// Run `work` while holding `deliveries`: each is extended every third of the time it is held for
    /// (`extendInterval()` of the PHP brokers), so none goes back to another worker while this
    /// one is still on it.
    pub async fn hold<F: Future>(&self, deliveries: &[&Delivery], work: F) -> F::Output {
        let mut beat = tokio::time::interval(self.beat());
        beat.tick().await;
        tokio::pin!(work);
        loop {
            tokio::select! {
                output = &mut work => return output,
                _ = beat.tick() => {
                    for delivery in deliveries {
                        // A missed beat costs a redelivery, never the work in hand.
                        let _ = self.extend(delivery).await;
                    }
                }
            }
        }
    }
}

/// The getting started guide (`guide.md`), compiled and run with the doctests.
#[cfg(doctest)]
#[doc = include_str!("../guide.md")]
pub struct GettingStarted;

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::error::Error as _;
    use std::fmt;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use futures_util::StreamExt;
    use futures_util::stream;
    use tokio::sync::Notify;

    use super::{Broker, Delivery, Envelope, Error, Pull, Receipt, Worker};

    /// In-process broker for testing `Worker::consume` end to end without NATS or Redis.
    pub(crate) struct MemoryBroker {
        pub(crate) beat: Duration,
        pull_delay: Duration,
        state: Arc<Mutex<MemoryState>>,
        available: Arc<Notify>,
    }

    #[derive(Default)]
    pub(crate) struct MemoryState {
        pending: VecDeque<usize>,
        next_id: usize,
        pub(crate) committed: Vec<usize>,
        pub(crate) rejected: Vec<(usize, bool)>,
        pub(crate) extended: Vec<usize>,
        pub(crate) pulls: Vec<usize>,
        pub(crate) hint: Option<crate::adaptive::Hint>,
    }

    impl MemoryBroker {
        pub(crate) fn worker(count: usize, beat: Duration) -> (Worker, Arc<Mutex<MemoryState>>, Arc<Notify>) {
            Self::worker_with_pull_delay(count, beat, Duration::ZERO)
        }

        pub(crate) fn worker_with_pull_delay(
            count: usize,
            beat: Duration,
            pull_delay: Duration,
        ) -> (Worker, Arc<Mutex<MemoryState>>, Arc<Notify>) {
            let state = Arc::new(Mutex::new(MemoryState {
                pending: (0..count).collect(),
                next_id: count,
                ..Default::default()
            }));
            let available = Arc::new(Notify::new());
            let worker = Self::attach(Arc::clone(&state), Arc::clone(&available), beat, pull_delay);
            (worker, state, available)
        }

        /// Attach another worker (e.g. a newly rolled-out pod) to the same in-memory broker state.
        pub(crate) fn attach(
            state: Arc<Mutex<MemoryState>>,
            available: Arc<Notify>,
            beat: Duration,
            pull_delay: Duration,
        ) -> Worker {
            let broker = Self { beat, pull_delay, state, available };
            Worker::new(Broker::Memory(broker), "memory-test")
        }

        pub(crate) fn push(state: &Arc<Mutex<MemoryState>>, available: &Arc<Notify>, count: usize) {
            let mut guard = state.lock().unwrap();
            for _ in 0..count {
                let id = guard.next_id;
                guard.next_id += 1;
                guard.pending.push_back(id);
            }
            drop(guard);
            available.notify_waiters();
        }

        pub(crate) fn pull(&self, room: usize) -> Pull<'_> {
            self.state.lock().unwrap().pulls.push(room);
            let state = Arc::clone(&self.state);
            let available = Arc::clone(&self.available);
            let pull_delay = self.pull_delay;
            stream::unfold((state, available, room, pull_delay), |(state, available, left, delay)| async move {
                if left == 0 {
                    return None;
                }
                if !delay.is_zero() {
                    tokio::time::sleep(delay).await;
                }
                loop {
                    let next = state.lock().unwrap().pending.pop_front();
                    if let Some(id) = next {
                        let delivery = Delivery {
                            envelope: Envelope {
                                pid: id.to_string(),
                                queue: "memory-test".to_owned(),
                                timestamp: 0,
                                payload: serde_json::json!({ "n": id }),
                            },
                            attempts: 0,
                            is_last_attempt: false,
                            max_attempts: None,
                            size: 16,
                            receipt: Receipt::Memory(id),
                            received: Instant::now(),
                        };
                        return Some((Ok(Some(delivery)), (state, available, left - 1, Duration::ZERO)));
                    }
                    // Wait briefly for new messages, then close the pull as a broker WAIT expiry.
                    if tokio::time::timeout(Duration::from_millis(20), available.notified()).await.is_err() {
                        return None;
                    }
                }
            })
            .boxed()
        }

        pub(crate) fn commit(&self, id: usize) {
            self.state.lock().unwrap().committed.push(id);
        }

        pub(crate) fn reject(&self, id: usize, terminal: bool) {
            self.state.lock().unwrap().rejected.push((id, terminal));
        }

        pub(crate) fn extend(&self, id: usize) {
            self.state.lock().unwrap().extended.push(id);
        }

        pub(crate) fn load_hint(&self) -> Option<crate::adaptive::Hint> {
            self.state.lock().unwrap().hint.filter(crate::adaptive::Hint::is_valid)
        }

        pub(crate) fn save_hint(&self, hint: crate::adaptive::Hint) {
            self.state.lock().unwrap().hint = Some(hint);
        }
    }

    #[derive(Debug)]
    struct Wrapped {
        message: &'static str,
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    }

    impl fmt::Display for Wrapped {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.message)
        }
    }

    impl std::error::Error for Wrapped {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            self.source.as_deref().map(|source| source as &(dyn std::error::Error + 'static))
        }
    }

    #[test]
    fn nats_error_exposes_underlying_source_without_duplicating_outer_message() {
        let root = std::io::Error::new(std::io::ErrorKind::ConnectionRefused, "connection refused");
        let outer = Wrapped { message: "failed to connect", source: Some(Box::new(root)) };
        let error = Error::Nats(Box::new(outer));

        assert_eq!(error.to_string(), "NATS: failed to connect");
        let source = error.source().expect("inner source should be exposed");
        assert_eq!(source.to_string(), "connection refused");
        assert!(source.source().is_none());
    }

    #[test]
    fn redis_io_error_does_not_repeat_its_message_as_source() {
        let root = std::io::Error::new(std::io::ErrorKind::TimedOut, "timed out");
        let error = Error::from(::redis::RedisError::from(root));

        assert_eq!(error.to_string(), "Redis: timed out");
        assert!(error.source().is_none());
    }

    #[test]
    fn redis_io_error_preserves_deeper_distinct_source() {
        let leaf = Wrapped { message: "cert expired", source: None };
        let outer = Wrapped { message: "tls failed", source: Some(Box::new(leaf)) };
        let io = std::io::Error::other(outer);
        let error = Error::from(::redis::RedisError::from(io));

        assert_eq!(error.to_string(), "Redis: tls failed");
        let source = error.source().expect("deeper distinct cause should be exposed");
        assert_eq!(source.to_string(), "cert expired");
        assert!(source.source().is_none());
    }

    #[tokio::test]
    async fn retry_until_retries_errors_until_step_finishes() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let attempts = AtomicUsize::new(0);
        let mut errors = Vec::new();
        super::retry_until(
            std::future::pending::<()>(),
            std::time::Duration::from_millis(5),
            |error| errors.push(error.to_string()),
            async |_stop| {
                let attempt = attempts.fetch_add(1, Ordering::SeqCst);
                if attempt < 2 { Err(Error::Dsn(format!("boom {attempt}"))) } else { Ok(()) }
            },
        )
        .await;

        assert_eq!(attempts.load(Ordering::SeqCst), 3);
        assert_eq!(errors, ["invalid queue DSN: boom 0", "invalid queue DSN: boom 1"]);
    }

    #[tokio::test]
    async fn retry_until_stops_immediately_during_backoff_pause() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let (tx, rx) = tokio::sync::oneshot::channel::<()>();
        let attempts = AtomicUsize::new(0);
        let mut errors = Vec::new();
        let started = std::time::Instant::now();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            let _ = tx.send(());
        });

        super::retry_until(
            async move {
                let _ = rx.await;
            },
            std::time::Duration::from_secs(60),
            |error| errors.push(error.to_string()),
            async |_stop| {
                attempts.fetch_add(1, Ordering::SeqCst);
                Err(Error::Lost)
            },
        )
        .await;

        assert_eq!(attempts.load(Ordering::SeqCst), 1);
        assert_eq!(errors.len(), 1);
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
    }

    #[tokio::test]
    async fn retry_until_does_not_sleep_when_stop_fired_during_failed_step() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let attempts = AtomicUsize::new(0);
        let mut errors = Vec::new();
        let started = std::time::Instant::now();

        super::retry_until(
            std::future::ready(()),
            std::time::Duration::from_secs(60),
            |error| errors.push(error.to_string()),
            async |stop| {
                attempts.fetch_add(1, Ordering::SeqCst);
                stop.await;
                Err(Error::Lost)
            },
        )
        .await;

        assert_eq!(attempts.load(Ordering::SeqCst), 1);
        assert_eq!(errors.len(), 1);
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
    }

    #[cfg(feature = "signal")]
    #[tokio::test]
    async fn shutdown_installs_signal_handlers_inside_runtime() {
        let _stop = super::shutdown().expect("shutdown signal handlers should install");
    }
}
