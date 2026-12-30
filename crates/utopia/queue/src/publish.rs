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
//! an acknowledgement that never came) rather than that it refused it. An attempt waits 2 seconds for
//! its answers, and no new one starts after 10 seconds. While the stream has no leader the last delay is
//! repeated until then. The read of the stream's
//! owner before a queue's first publish is repeated on the same schedule when no stream answers. When
//! it gets no answer at all the message is handed to the client all the same, which can still send it
//! after reconnecting. A message handed over without a connection is not handed over again before the
//! next one.
//!
//! On Redis a message is pushed onto `utopia-queue.queue.<name>`.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use async_nats::HeaderMap;
use async_nats::connection::State;
use async_nats::jetstream::context::{
    ConsumerInfoErrorKind, GetStreamError, GetStreamErrorKind, PublishError, PublishErrorKind, RequestError,
    RequestErrorKind,
};
use async_nats::jetstream::stream::RawMessageErrorKind;
use async_nats::jetstream::{Context, ErrorCode};
use futures_util::future::BoxFuture;
use futures_util::stream::FuturesUnordered;
use futures_util::{FutureExt, StreamExt};
use redis::aio::{ConnectionManager, ConnectionManagerConfig};
use serde_json::Value;
use utopia_dsn::Dsn;

use crate::metrics::{Failures, Waiters};
use crate::nats::{CONSUMER, CONTENT_TYPE, distinct, nats, token};
use crate::provision::{IDENTITY, NAMESPACE};
use crate::{Error, Provision, Result, Worker};

/// `Codec\Json::contentType()`.
pub const JSON: &str = "application/json";
const MESSAGE_ID: &str = "Nats-Msg-Id";

/// The lists `Broker\Redis::getFailedCount()` adds up.
const FAILED: [&str; 3] = ["failed", "dead", "poison"];
/// The HTTP-like code JetStream answers for a stream or a consumer that does not exist.
const NOT_FOUND: usize = 404;

/// `Broker\Nats::PUBLISH_RETRY_DELAYS`: the wait before each republish.
const RETRY_DELAYS: [Duration; 4] =
    [Duration::ZERO, Duration::from_millis(250), Duration::from_secs(1), Duration::from_secs(2)];
/// `Broker\Nats::PUBLISH_RETRY_BUDGET`: no republish starts after this.
const RETRY_BUDGET: Duration = Duration::from_secs(10);
/// How long a publish waits for a connection, measured from its first attempt across reconnects.
const CONNECTION_BUDGET: Duration = Duration::from_secs(30);
/// Separate limits for messages the client holds and those that need a connection before sending.
const CONNECTION_WAITERS: usize = 256;
/// How many messages the client holds for a connection it has lost.
const HELD_MESSAGES: usize = 8192;
/// How often a publish whose message the client holds looks whether it has reconnected.
const RECONNECT_POLL: Duration = Duration::from_millis(100);
/// `ConnectionOptions::$requestTimeout`: how long one JetStream API request or acknowledgement may
/// take, but for the reads of a publish ([`ANSWER_TIMEOUT`]). The client's own default for an API request is the whole [`RETRY_BUDGET`].
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
/// How long one step of a publish waits before the publish is repeated. The message keeps its id, so
/// a step that was only slow is not stored twice, and its answer still counts for [`REQUEST_TIMEOUT`].
const ANSWER_TIMEOUT: Duration = Duration::from_secs(2);
/// The default `_APP_REDIS_TIMEOUT` of the PHP publishers: how long a connect or a push may take. A push
/// that times out may still be stored, so the client's own 500 ms would store a message twice.
const REDIS_TIMEOUT: Duration = Duration::from_secs(3);

/// Publishes to one queue connection: a `nats://` or `redis://` DSN, as the PHP producers'
/// `publisher_<name>` pools take it.
///
/// What it fails to enqueue is counted by queue in `messaging.publish.failures`, and what waits for a
/// connection in `messaging.publish.waiting`, on the global meter provider installed when the publisher was made.
pub struct Publisher {
    broker: Broker,
    failures: Failures,
}

/// One publish in progress. It is counted when it is dropped.
struct Publishing<'a> {
    failures: &'a Failures,
    queue: &'a str,
    messages: usize,
    failed: bool,
}

impl Drop for Publishing<'_> {
    fn drop(&mut self) {
        self.failures.published(self.queue, self.messages, self.failed);
    }
}

#[expect(clippy::large_enum_variant, reason = "one per connection")]
enum Broker {
    Nats(Nats),
    Redis(ConnectionManager),
}

struct Nats {
    js: Context,
    /// `js` for the reads of a publish, which wait [`ANSWER_TIMEOUT`].
    publishing: Context,
    /// The DSN's stream configuration, for a queue whose stream does not exist yet.
    provision: Provision,
    /// The queue identity each stream was read once and found to belong to
    /// (`Broker\Nats::$ownedStreams`).
    owned: Mutex<HashMap<String, String>>,
    duplicates: AtomicU64,
    waiters: Waiters,
    held_waiters: Waiters,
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
                let client = options
                    .client_capacity(HELD_MESSAGES)
                    .retry_on_initial_connect()
                    .connect(server)
                    .await
                    .map_err(nats)?;
                Ok(Self::nats(async_nats::jetstream::new(client), provision))
            }
            "redis" => {
                let client = redis::Client::open(dsn)?;
                let config = ConnectionManagerConfig::new()
                    .set_connection_timeout(Some(REDIS_TIMEOUT))
                    .set_response_timeout(Some(REDIS_TIMEOUT));
                Ok(Self::new(Broker::Redis(client.get_connection_manager_with_config(config).await?)))
            }
            scheme => Err(Error::Dsn(format!("expected the nats or redis scheme, got {scheme}"))),
        }
    }

    /// A publisher on an existing JetStream context. A missing stream is created as `provision`
    /// describes it. Whatever `js` waits, the reads of a publish wait 2 seconds, and its
    /// acknowledgements and every other request 5. What is held for a lost connection is up to the client's
    /// own capacity.
    pub fn nats(mut js: Context, provision: Provision) -> Self {
        js.set_timeout(REQUEST_TIMEOUT);
        let mut publishing = js.clone();
        publishing.set_timeout(ANSWER_TIMEOUT);
        Self::new(Broker::Nats(Nats {
            js,
            publishing,
            provision,
            owned: Mutex::default(),
            duplicates: AtomicU64::new(0),
            held_waiters: Waiters::new(&opentelemetry::global::meter("utopia-queue"), CONNECTION_WAITERS),
            waiters: Waiters::new(&opentelemetry::global::meter("utopia-queue"), CONNECTION_WAITERS),
        }))
    }

    fn new(broker: Broker) -> Self {
        Self { broker, failures: Failures::new(&opentelemetry::global::meter("utopia-queue")) }
    }

    /// `publish(new Queue($queue), $payload)`: enqueues one message and returns its `pid`.
    ///
    /// The payload is a PHP array: a JSON object or list.
    pub async fn publish(&self, queue: &str, payload: &Value) -> Result<String> {
        let pid = crate::id::uniqid();
        let data = encode(queue, payload, now(), &pid)?;
        self.enqueue(queue, vec![(pid.clone(), data)], true).await?;
        Ok(pid)
    }

    /// [`Self::publish`] for a caller that reports the failure: on NATS the message is not handed to a
    /// client that is known to be disconnected.
    pub async fn publish_connected(&self, queue: &str, payload: &Value) -> Result<String> {
        let pid = crate::id::uniqid();
        let data = encode(queue, payload, now(), &pid)?;
        self.enqueue(queue, vec![(pid.clone(), data)], false).await?;
        Ok(pid)
    }

    /// `publishMany()`: enqueues every payload in one round trip, each under its own `pid`.
    pub async fn publish_many(&self, queue: &str, payloads: &[Value]) -> Result<Vec<String>> {
        let timestamp = now();
        let mut messages = Vec::with_capacity(payloads.len());
        for payload in payloads {
            let pid = crate::id::uniqid();
            let data = encode(queue, payload, timestamp, &pid)?;
            messages.push((pid, data));
        }
        let pids = messages.iter().map(|(pid, _)| pid.clone()).collect();
        if messages.is_empty() {
            return Ok(pids);
        }
        self.enqueue(queue, messages, true).await?;
        Ok(pids)
    }

    /// `getQueueSize(new Queue($queue), $failed)`: the messages waiting on the queue, or the ones
    /// it keeps as failed.
    ///
    /// On NATS these are the work consumer's pending messages and the dead stream's messages; a
    /// stream or consumer that is not provisioned yet counts 0. On Redis they are the length of
    /// the waiting list and of the failed, dead and poison lists together.
    pub async fn size(&self, queue: &str, failed: bool) -> Result<u64> {
        match &self.broker {
            Broker::Nats(broker) => broker.size(queue, failed).await,
            Broker::Redis(redis) => {
                let mut redis = redis.clone();
                let lists: &[&str] = if failed { &FAILED } else { &["queue"] };
                let mut size = 0;
                for list in lists {
                    let length: u64 =
                        redis::cmd("LLEN").arg(format!("{NAMESPACE}.{list}.{queue}")).query_async(&mut redis).await?;
                    size += length;
                }
                Ok(size)
            }
        }
    }

    /// `hold`: whether a client without a connection may keep the messages for the next one.
    async fn enqueue(&self, queue: &str, messages: Vec<(String, Vec<u8>)>, hold: bool) -> Result<()> {
        // Counted as failed unless the publish ends with the messages stored, also when the caller
        // stops waiting for it.
        let mut publish = Publishing { failures: &self.failures, queue, messages: messages.len(), failed: true };
        let enqueued = match &self.broker {
            Broker::Nats(broker) => broker.publish(queue, messages, hold).await,
            Broker::Redis(redis) => {
                let mut redis = redis.clone();
                let mut push = redis::cmd("LPUSH");
                push.arg(format!("{NAMESPACE}.queue.{queue}"));
                for (_, data) in messages {
                    push.arg(data);
                }
                push.exec_async(&mut redis).await.map_err(Error::from)
            }
        };
        publish.failed = enqueued.is_err();
        enqueued
    }

    /// `getQueueAge()`: how long the oldest message no worker has taken yet has waited, in seconds.
    ///
    /// 0 for a queue with none waiting or not created yet, and for a message whose envelope cannot be
    /// read.
    pub async fn age(&self, queue: &str) -> Result<u64> {
        let oldest = match &self.broker {
            Broker::Nats(broker) => broker.oldest(queue).await?,
            Broker::Redis(redis) => {
                redis::cmd("LINDEX")
                    .arg(format!("{NAMESPACE}.queue.{queue}"))
                    .arg(-1)
                    .query_async::<Option<Vec<u8>>>(&mut redis.clone())
                    .await?
            }
        };
        Ok(oldest.map_or(0, |data| waited(&data, now())))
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

/// The acknowledgements of one publish's attempts, each with how many of its messages were already
/// stored.
type Answers = FuturesUnordered<BoxFuture<'static, std::result::Result<u64, PublishError>>>;

/// Why a publish failed, and whether another attempt can succeed.
enum Attempt {
    /// No stream answered: one is missing, or electing a leader.
    NoResponders(Error),
    /// The connection was lost, the acknowledgement never came, or an earlier attempt at the same
    /// message is still in process.
    Lost(Error),
    /// The client was handed the message without a connection, after so many connections, and got no
    /// acknowledgement. It holds the message until the next one.
    Held(Error, u64),
    /// Refused: it would be refused identically again.
    Refused(Error),
}

impl Nats {
    /// `publishEnvelope()` and `publishMany()`: every message is sent before any acknowledgement
    /// is read, and the whole batch is republished while the failure is one worth waiting out.
    async fn publish(&self, queue: &str, messages: Vec<(String, Vec<u8>)>, hold: bool) -> Result<()> {
        let subject = format!("q.{}.normal", token(queue).to_lowercase());
        let messages: Vec<(String, bytes::Bytes)> =
            messages.into_iter().map(|(pid, data)| (pid, data.into())).collect();
        let started = Instant::now();
        let mut deadline = started + RETRY_BUDGET;
        let connection = started + CONNECTION_BUDGET;
        let mut provisioned = false;
        let mut republishes = 0;
        let mut answers = Answers::new();
        loop {
            let attempted = Instant::now();
            let (error, last) = match self
                .provisioning_if_absent(queue, &subject, &messages, &mut provisioned, &mut answers, hold)
                .await
            {
                Ok(()) => return Ok(()),
                // The server says so at once, and an election can outlast the schedule.
                Err(Attempt::NoResponders(error)) => (error, RETRY_DELAYS.last()),
                Err(Attempt::Lost(error)) => (error, None),
                Err(Attempt::Held(error, connects)) => {
                    let waiter = if hold { self.held_waiters.enter() } else { self.waiters.enter() };
                    // A client holding the message gets its usual retry window even when every
                    // longer wait is taken. Do not send another copy into a disconnected client.
                    let until = match waiter {
                        Some(_) => connection,
                        None if hold => deadline.min(connection),
                        None if self.stored(&mut answers) => return Ok(()),
                        None => return Err(error),
                    };
                    while Instant::now() < until && self.disconnected().is_some_and(|n| hold || n == connects) {
                        tokio::time::sleep(RECONNECT_POLL).await;
                    }
                    if hold && (self.disconnected().is_some() || Instant::now() >= until) {
                        return if self.stored(&mut answers) { Ok(()) } else { Err(error) };
                    }
                    if self.disconnected().is_none() {
                        deadline = Instant::now() + RETRY_BUDGET;
                    }
                    (error, None)
                }
                Err(Attempt::Refused(_)) if self.stored(&mut answers) => return Ok(()),
                Err(Attempt::Refused(error)) => return Err(error),
            };
            // An attempt that waited for an answer has waited out its delay.
            let delay = RETRY_DELAYS
                .get(republishes)
                .or(last)
                .map(|delay| delay.saturating_sub(attempted.elapsed()))
                .filter(|delay| Instant::now() + *delay < deadline);
            if let Some(delay) = delay {
                tokio::time::sleep(delay).await;
            }
            if self.stored(&mut answers) {
                return Ok(());
            }
            if delay.is_none() {
                return Err(error);
            }
            republishes += 1;
        }
    }

    /// Whether an answer that is already here says an attempt's messages are stored.
    fn stored(&self, answers: &mut Answers) -> bool {
        while let Some(Some(answer)) = answers.next().now_or_never() {
            if let Ok(duplicates) = answer {
                self.duplicates.fetch_add(duplicates, Ordering::Relaxed);
                return true;
            }
        }
        false
    }

    /// `provisioningIfAbsent()`: checks the stream's owner, then publishes. Only a stream known to
    /// be absent is created, once.
    async fn provisioning_if_absent(
        &self,
        queue: &str,
        subject: &str,
        messages: &[(String, bytes::Bytes)],
        provisioned: &mut bool,
        answers: &mut Answers,
        hold: bool,
    ) -> std::result::Result<(), Attempt> {
        // A client that has lost its connection can still send what it is handed once it is back, so an
        // owner nobody answered for does not hold the message back. The next publish asks again. A name the
        // stream does not keep could be meant for another queue's stream, so it waits for the answer.
        let unread = match self.guard(queue).await {
            Ok(()) => false,
            Err(Attempt::Lost(_)) if distinct(queue) => true,
            Err(failed) => return Err(failed),
        };
        match self.attempt(subject, messages, answers, hold).await {
            Err(Attempt::Lost(Error::Nats(error))) if unread => Err(Attempt::Lost(unowned(&error))),
            Err(Attempt::Held(Error::Nats(error), connects)) if unread => Err(Attempt::Held(unowned(&error), connects)),
            Err(Attempt::NoResponders(_)) if !*provisioned && self.absent(queue).await => {
                *provisioned = true;
                Worker::provision(&self.js, queue, &self.provision).await.map_err(Attempt::Refused)?;
                self.attempt(subject, messages, answers, hold).await
            }
            outcome => outcome,
        }
    }

    /// How many connections the client has had, when it has none now.
    fn disconnected(&self) -> Option<u64> {
        let client = self.js.client();
        (client.connection_state() != State::Connected).then(|| client.statistics().connects.load(Ordering::Relaxed))
    }

    /// Sends every message, then waits for this attempt's answer or an earlier one's.
    async fn attempt(
        &self,
        subject: &str,
        messages: &[(String, bytes::Bytes)],
        answers: &mut Answers,
        hold: bool,
    ) -> std::result::Result<(), Attempt> {
        let disconnected = self.disconnected();
        if let (Some(connects), false) = (disconnected, hold) {
            return Err(Attempt::Held(nats("the client is not connected"), connects));
        }
        let mut acks = Vec::with_capacity(messages.len());
        for (pid, data) in messages {
            // A fresh map per message, as contentTypeHeader() makes one: the id is per message.
            let mut headers = HeaderMap::new();
            headers.insert(CONTENT_TYPE, JSON);
            headers.insert(MESSAGE_ID, pid.as_str());
            let sending = self.js.publish_with_headers(subject.to_owned(), headers, data.clone());
            acks.push(match tokio::time::timeout(ANSWER_TIMEOUT, sending).await {
                Ok(Ok(ack)) => ack,
                Ok(Err(error)) if error.kind() != PublishErrorKind::TimedOut => return Err(attempt(error)),
                // The client is full of messages it could not send yet, and did not take this one.
                _ => return Err(Attempt::Lost(nats("the client did not take the message in time"))),
            });
        }
        answers.push(Box::pin(async move {
            let mut duplicates = 0;
            for ack in acks {
                duplicates += u64::from(ack.await?.duplicate);
            }
            Ok(duplicates)
        }));
        let unanswered = tokio::time::sleep(ANSWER_TIMEOUT);
        tokio::pin!(unanswered);
        let error = loop {
            let answer = tokio::select! {
                biased;
                answer = answers.next() => answer,
                () = &mut unanswered => None,
            };
            match answer {
                Some(Ok(duplicates)) => {
                    self.duplicates.fetch_add(duplicates, Ordering::Relaxed);
                    return Ok(());
                }
                Some(Err(error)) => match attempt(error) {
                    // An earlier attempt that ran out says nothing about the others.
                    Attempt::Lost(_) if !answers.is_empty() => {}
                    Attempt::Lost(error) => break error,
                    failed => return Err(failed),
                },
                None => break nats("timed out: didn't receive ack in time"),
            }
        };
        Err(match disconnected {
            Some(connects) => Attempt::Held(error, connects),
            None => Attempt::Lost(error),
        })
    }

    /// `getQueueSize()` and `getFailedCount()`, with `count()`'s 0 for what JetStream answers 404.
    async fn size(&self, queue: &str, failed: bool) -> Result<u64> {
        let stream = work_stream(queue);
        if failed {
            return match self.js.get_stream(format!("{stream}_DEAD")).await {
                Ok(dead) => Ok(dead.cached_info().state.messages),
                Err(error) if matches!(error.kind(), GetStreamErrorKind::JetStream(e) if e.code() == NOT_FOUND) => {
                    Ok(0)
                }
                Err(error) => Err(nats(error)),
            };
        }
        let work = self.js.get_stream_no_info(&stream).await.map_err(nats)?;
        match work.consumer_info(CONSUMER).await {
            Ok(consumer) => Ok(consumer.num_pending),
            Err(error) => match error.kind() {
                ConsumerInfoErrorKind::NotFound | ConsumerInfoErrorKind::StreamNotFound => Ok(0),
                ConsumerInfoErrorKind::JetStream(e) if e.code() == NOT_FOUND => Ok(0),
                _ => Err(nats(error)),
            },
        }
    }

    /// `streamIsAbsent()`: only JetStream's "stream not found" says absent. A stream electing a
    /// leader, or a read that timed out, is not.
    async fn absent(&self, queue: &str) -> bool {
        match self.publishing.get_stream(work_stream(queue)).await {
            Ok(_) => false,
            Err(error) => matches!(
                error.kind(),
                GetStreamErrorKind::JetStream(e) if e.error_code() == ErrorCode::STREAM_NOT_FOUND
            ),
        }
    }

    /// The message after the last one the workers' consumer delivered. `None` when none is waiting, and
    /// for what JetStream answers "not found" for: a stream or a consumer nothing has created, or a
    /// message that has been delivered and removed since.
    async fn oldest(&self, queue: &str) -> Result<Option<Vec<u8>>> {
        let missing = |error: &async_nats::jetstream::Error| error.code() == 404;
        let stream = match self.js.get_stream(work_stream(queue)).await {
            Ok(stream) => stream,
            Err(error) if matches!(error.kind(), GetStreamErrorKind::JetStream(e) if missing(&e)) => return Ok(None),
            Err(error) => return Err(nats(error)),
        };
        let consumer = match stream.consumer_info(CONSUMER).await {
            Ok(consumer) => consumer,
            Err(error) if matches!(error.kind(), ConsumerInfoErrorKind::JetStream(e) if missing(&e)) => {
                return Ok(None);
            }
            Err(error) => return Err(nats(error)),
        };
        if consumer.num_pending == 0 {
            return Ok(None);
        }
        match stream.get_raw_message(consumer.delivered.stream_sequence + 1).await {
            Ok(message) => Ok(Some(message.payload.to_vec())),
            Err(error)
                if matches!(error.kind(), RawMessageErrorKind::NoMessageFound)
                    || matches!(error.kind(), RawMessageErrorKind::JetStream(e) if missing(&e)) =>
            {
                Ok(None)
            }
            Err(error) => Err(nats(error)),
        }
    }

    /// `guardOnce()`: refuses to publish into a stream another queue owns, at the cost of one
    /// read per queue per process. Only a stream confirmed to be this queue's own is remembered,
    /// under the queue's identity, so a second queue whose name maps to the same stream is still
    /// checked. An absent stream is created by [`Worker::provision`], which runs the same check.
    /// A read that got no answer is [`Attempt::Lost`] and says nothing about the owner; an error
    /// JetStream answered with is a refusal, as `guardStreamName()` rethrows it.
    async fn guard(&self, queue: &str) -> std::result::Result<(), Attempt> {
        let stream = work_stream(queue);
        let identity = identity(queue);
        if self.owned.lock().unwrap_or_else(|e| e.into_inner()).get(&stream) == Some(&identity) {
            return Ok(());
        }
        let Ok(read) = tokio::time::timeout(ANSWER_TIMEOUT, self.publishing.get_stream(&stream)).await else {
            return Err(Attempt::Lost(nats("the stream's owner could not be read in time")));
        };
        let owner = match read {
            Ok(found) => found.cached_info().config.metadata.get(IDENTITY).cloned(),
            Err(error) if matches!(error.kind(), GetStreamErrorKind::JetStream(e) if e.error_code() == ErrorCode::STREAM_NOT_FOUND) =>
            {
                return Ok(());
            }
            Err(error) => return Err(unread(error)),
        };
        match owner {
            Some(owner) if owner == identity => {
                self.owned.lock().unwrap_or_else(|e| e.into_inner()).insert(stream, identity);
                Ok(())
            }
            Some(owner) => Err(Attempt::Refused(Error::Dsn(format!(
                "NATS stream \"{stream}\" already belongs to queue \"{owner}\", not \"{identity}\"; rename one queue"
            )))),
            // A stream with no owner recorded is published to, and read again next time.
            None => Ok(()),
        }
    }
}

fn unowned(error: &async_nats::Error) -> Error {
    nats(format!("{error}; the stream's owner was not read"))
}

fn attempt(error: PublishError) -> Attempt {
    match error.kind() {
        // async-nats reports a 503 No Responders as StreamNotFound.
        PublishErrorKind::StreamNotFound => Attempt::NoResponders(nats(error)),
        PublishErrorKind::TimedOut | PublishErrorKind::BrokenPipe => Attempt::Lost(nats(error)),
        PublishErrorKind::Other if in_process(&error) => Attempt::Lost(nats(error)),
        _ => Attempt::Refused(nats(error)),
    }
}

/// Whether the stream is still storing an earlier message of this id. Another attempt learns whether it did.
fn in_process(error: &PublishError) -> bool {
    std::error::Error::source(error)
        .and_then(|source| source.downcast_ref::<async_nats::jetstream::Error>())
        .is_some_and(|error| error.error_code() == ErrorCode::STREAM_DUPLICATE_MESSAGE_CONFLICT)
}

/// Why the stream's owner could not be read. A request that got no answer says nothing about the
/// stream; an answer that is an error would be the same again.
fn unread(error: GetStreamError) -> Attempt {
    let request = std::error::Error::source(&error)
        .and_then(|source| source.downcast_ref::<RequestError>())
        .map(|request| request.kind());
    match request {
        Some(RequestErrorKind::NoResponders) => Attempt::NoResponders(nats(error)),
        Some(RequestErrorKind::TimedOut | RequestErrorKind::Other) => Attempt::Lost(nats(error)),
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
    let envelope = Envelope { pid, queue, timestamp, payload };
    serde_json::to_vec(&envelope).map_err(|error| Error::Payload(error.to_string()))
}

/// The job envelope, with its keys in the order PHP writes them.
#[derive(serde::Serialize)]
struct Envelope<'a> {
    pid: &'a str,
    queue: &'a str,
    timestamp: i64,
    payload: &'a Value,
}

/// Seconds from an envelope's `timestamp` to `now`, 0 when it has none that can be read.
fn waited(envelope: &[u8], now: i64) -> u64 {
    let envelope: Value = crate::json::read_value(envelope).unwrap_or_default();
    envelope["timestamp"].as_i64().map_or(0, |timestamp| u64::try_from(now.saturating_sub(timestamp)).unwrap_or(0))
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
    fn writes_the_envelope_php_writes() {
        let payload =
            serde_json::json!({ "project": { "$id": "p1" }, "metrics": [{ "key": "network.requests", "value": 1 }] });
        assert_eq!(
            String::from_utf8(encode("v1-stats-usage", &payload, 1_700_000_000, "6566b1e0a1b2c3.12345678").unwrap())
                .unwrap(),
            r#"{"pid":"6566b1e0a1b2c3.12345678","queue":"v1-stats-usage","timestamp":1700000000,"payload":{"project":{"$id":"p1"},"metrics":[{"key":"network.requests","value":1}]}}"#
        );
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
    fn a_message_has_waited_since_its_envelope_was_written() {
        let envelope = encode("q", &serde_json::json!({}), 1_700_000_000, "x").unwrap();
        assert_eq!(waited(&envelope, 1_700_000_061), 61);
        // A clock behind the publisher's, and bytes that name no moment.
        assert_eq!(waited(&envelope, 1_699_999_999), 0);
        assert_eq!(waited(b"\x82\xa3pid", 1_700_000_061), 0);
        assert_eq!(waited(b"{}", 1_700_000_061), 0);
        // Nested as deep as a job may be, and past what is read.
        let nested = |levels: usize| {
            format!(r#"{{"timestamp":1700000000,"payload":{}{}}}"#, "[".repeat(levels), "]".repeat(levels))
        };
        assert_eq!(waited(nested(514).as_bytes(), 1_700_000_061), 61);
        assert_eq!(waited(nested(544).as_bytes(), 1_700_000_061), 0);
    }

    const STORED: &str = r#"{"stream":"Q_Q","seq":1}"#;
    const DUPLICATE: &str = r#"{"stream":"Q_Q","seq":1,"duplicate":true}"#;
    const IN_PROCESS: &str =
        r#"{"error":{"code":409,"err_code":10158,"description":"duplicate message id is in process"}}"#;
    const FULL: &str = r#"{"error":{"code":503,"err_code":10077,"description":"maximum messages exceeded"}}"#;

    /// A NATS server that answers each publish with the next of `answers`, the last one from then
    /// on. The ids it was sent come back in order.
    async fn answering(answers: &'static [&'static str]) -> (Publisher, tokio::sync::mpsc::UnboundedReceiver<String>) {
        use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (sent, ids) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            let (mut read, mut write) = listener.accept().await.unwrap().0.into_split();
            write
                .write_all(b"INFO {\"server_id\":\"t\",\"version\":\"2.12.0\",\"proto\":1,\"headers\":true,\"max_payload\":1048576}\r\n")
                .await
                .unwrap();
            let mut lines = BufReader::new(&mut read);
            let (mut sid, mut answers, mut line) = (String::new(), answers.iter(), String::new());
            let mut last = "";
            while lines.read_line(&mut line).await.unwrap_or(0) > 0 {
                let words: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
                line.clear();
                match words[0].as_str() {
                    "PING" => write.write_all(b"PONG\r\n").await.unwrap(),
                    "SUB" => sid = words.last().unwrap().clone(),
                    "PUB" | "HPUB" => {
                        let mut data = vec![0; words.last().unwrap().parse::<usize>().unwrap() + 2];
                        lines.read_exact(&mut data).await.unwrap();
                        let answer = if words[1].starts_with("$JS.API") {
                            r#"{"error":{"code":404,"err_code":10059,"description":"stream not found"}}"#
                        } else {
                            let text = String::from_utf8_lossy(&data).into_owned();
                            let id = text.lines().find_map(|line| line.strip_prefix("Nats-Msg-Id: ")).unwrap();
                            sent.send(id.to_owned()).unwrap();
                            last = answers.next().unwrap_or(&last);
                            last
                        };
                        let reply = format!("MSG {} {sid} {}\r\n{answer}\r\n", words[2], answer.len());
                        write.write_all(reply.as_bytes()).await.unwrap();
                    }
                    _ => {}
                }
            }
        });
        (Publisher::connect(&format!("nats://{address}")).await.unwrap(), ids)
    }

    fn drain(mut ids: tokio::sync::mpsc::UnboundedReceiver<String>) -> Vec<String> {
        std::iter::from_fn(|| ids.try_recv().ok()).collect()
    }

    #[tokio::test]
    async fn repeats_a_message_that_is_still_in_process() {
        let (publisher, ids) = answering(&[IN_PROCESS, IN_PROCESS, DUPLICATE]).await;
        let id = publisher.publish("q", &serde_json::json!({ "a": 1 })).await.unwrap();
        let reported = publisher.publish_connected("q", &serde_json::json!({ "a": 2 })).await.unwrap();
        assert_eq!(drain(ids), [id.as_str(), &id, &id, &reported]);
        assert_eq!(publisher.duplicates(), 2);
    }

    #[tokio::test]
    async fn repeats_a_batch_with_a_message_in_process_under_the_same_ids() {
        let (publisher, ids) = answering(&[STORED, IN_PROCESS, DUPLICATE, STORED]).await;
        let batch = [serde_json::json!({ "a": 1 }), serde_json::json!({ "a": 2 })];
        let sent = publisher.publish_many("q", &batch).await.unwrap();
        assert_eq!(drain(ids), [sent.clone(), sent].concat());
        assert_eq!(publisher.duplicates(), 1);
    }

    #[tokio::test]
    async fn gives_up_on_a_message_that_stays_in_process() {
        let (publisher, ids) = answering(&[IN_PROCESS]).await;
        publisher.publish("q", &serde_json::json!({ "a": 1 })).await.unwrap_err();
        assert_eq!(drain(ids).len(), 1 + RETRY_DELAYS.len());
    }

    #[tokio::test]
    async fn does_not_repeat_a_refused_message() {
        let (publisher, ids) = answering(&[FULL]).await;
        publisher.publish("q", &serde_json::json!({ "a": 1 })).await.unwrap_err();
        assert_eq!(drain(ids).len(), 1);
    }
}
