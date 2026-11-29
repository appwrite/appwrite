//! [`Provision`]: a queue's streams and work consumer, created or rewritten as `Broker\Nats`
//! provisions them (`ensure()` and `provisionOnce()`), from the same DSN query.

use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::time::Duration;

use async_nats::jetstream::consumer::{self, AckPolicy, PullConsumer};
use async_nats::jetstream::context::{CreateStreamErrorKind, GetStreamErrorKind};
use async_nats::jetstream::stream::{self, ConsumerErrorKind, DiscardPolicy, RetentionPolicy, StorageType};
use async_nats::jetstream::{Context, ErrorCode};
use utopia_dsn::Dsn;

use super::{CONSUMER, Error, Result, SPARE_DELIVERY, nats, token};

/// Stream metadata naming the queue that owns a stream (`Broker\Nats::METADATA_IDENTITY`).
const IDENTITY: &str = "utopia_queue_identity";
/// The namespace `Utopia\Queue\Queue` defaults to, which every Appwrite queue uses.
const NAMESPACE: &str = "utopia-queue";
/// JetStream's stream-name byte limit.
const MAX_STREAM_NAME: usize = 255;
/// `Broker\Nats::PROVISION_ATTEMPTS` and `PROVISION_BACKOFF_US`: a cold replicated stream
/// created by several workers at once times out until one of them wins.
const ATTEMPTS: u32 = 5;
const BACKOFF: Duration = Duration::from_millis(500);

/// A queue's stream and consumer configuration: `Broker\Nats`'s constructor parameters, with its
/// defaults. Storage is always file, and nothing sets `inactiveThreshold`, as nothing in a DSN can.
#[derive(Debug, Clone, PartialEq)]
pub struct Provision {
    /// How long a delivery is held before it is redelivered (`ackWait`).
    pub ack_wait: Duration,
    /// Deliveries a message gets; the consumer allows one more, for the worker to dead-letter.
    pub max_deliver: u64,
    /// Copies of each stream in a cluster (`replicas`).
    pub replicas: usize,
    /// Redelivery delays, the last repeating. The first is `ack_wait`, and there are fewer
    /// than `max_deliver`.
    pub backoff: Option<Vec<Duration>>,
    /// How long a dead letter is kept; `None` keeps it.
    pub dead_max_age: Option<Duration>,
    /// How long a message id is remembered to drop a duplicate publish (`duplicateWindow`).
    pub duplicate_window: Duration,
    /// How long a message is kept; `None` keeps it.
    pub max_age: Option<Duration>,
    /// The largest message the stream takes, in bytes; `None` is the server's limit.
    pub max_msg_size: Option<i32>,
    /// -1 is unlimited.
    pub max_msgs: i64,
    /// -1 is unlimited.
    pub max_bytes: i64,
    /// What a full stream drops to take a new message (`discard`).
    pub discard: DiscardPolicy,
    /// Deliveries all workers may hold at once (`maxAckPending`); `None` is the server's default.
    pub max_ack_pending: Option<i64>,
    /// Pull requests the consumer keeps open at once (`maxWaiting`); `None` is the server's default.
    pub max_waiting: Option<i64>,
}

impl Default for Provision {
    fn default() -> Self {
        Self {
            ack_wait: Duration::from_secs(30),
            max_deliver: 5,
            replicas: 1,
            backoff: None,
            dead_max_age: None,
            duplicate_window: Duration::from_secs(120),
            max_age: None,
            max_msg_size: None,
            max_msgs: -1,
            max_bytes: -1,
            discard: DiscardPolicy::Old,
            max_ack_pending: None,
            max_waiting: None,
        }
    }
}

impl Provision {
    /// The configuration a `nats://` DSN's query sets, read as `Broker\Nats::dsnArguments()`
    /// reads it, and checked as its constructor checks it. An unknown or repeated parameter is
    /// refused, as is any number written other than plainly.
    pub fn from_dsn(dsn: &Dsn) -> Result<Self> {
        let mut provision = Self::default();
        let mut seen = Vec::new();
        let mut ack_wait = None;
        for pair in dsn.query().unwrap_or_default().split('&').filter(|pair| !pair.is_empty()) {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            let name = String::from_utf8_lossy(&php_std::encoding::urldecode(name.as_bytes())).into_owned();
            let value = String::from_utf8_lossy(&php_std::encoding::urldecode(value.as_bytes())).into_owned();
            if seen.contains(&name) {
                return Err(invalid(format!("parameter '{name}' is given more than once in the NATS broker DSN")));
            }
            let value = value.as_str();
            match name.as_str() {
                "ackWait" => ack_wait = Some(seconds(&name, value)?.max(Duration::from_secs(1))),
                "maxDeliver" => provision.max_deliver = count(&name, value)?.max(1) as u64,
                "replicas" => provision.replicas = count(&name, value)?.max(1) as usize,
                "backoff" => {
                    let steps =
                        value.split(',').map(|step| seconds(&name, step).map(|d| d.max(Duration::from_secs(1))));
                    provision.backoff = Some(steps.collect::<Result<_>>()?);
                }
                // 0 keeps dead letters forever.
                "deadMaxAge" => provision.dead_max_age = Some(seconds(&name, value)?).filter(|age| !age.is_zero()),
                "duplicateWindow" => provision.duplicate_window = positive(&name, seconds(&name, value)?)?,
                "maxAge" => provision.max_age = Some(positive(&name, seconds(&name, value)?)?),
                "maxMsgSize" => {
                    provision.max_msg_size = Some(
                        i32::try_from(at_least(&name, count(&name, value)?, 1)?)
                            .map_err(|_| invalid(format!("maxMsgSize is too large, got \"{value}\"")))?,
                    )
                }
                "maxMsgs" => provision.max_msgs = limit(&name, value)?,
                "maxBytes" => provision.max_bytes = limit(&name, value)?,
                "discard" => {
                    provision.discard = match value.to_lowercase().as_str() {
                        "old" => DiscardPolicy::Old,
                        "new" => DiscardPolicy::New,
                        _ => return Err(invalid(format!("discard must be 'old' or 'new', got \"{value}\""))),
                    }
                }
                "maxAckPending" => provision.max_ack_pending = Some(at_least(&name, count(&name, value)?, 1)?),
                "maxWaiting" => provision.max_waiting = Some(at_least(&name, count(&name, value)?, 1)?),
                _ => return Err(invalid(format!("unknown parameter '{name}' in the NATS broker DSN"))),
            }
            seen.push(name);
        }

        // As dsnArguments(): an explicit ackWait rewrites the schedule's first step, otherwise
        // the first step is the ack wait, and a maxDeliver lowered into the schedule trims it.
        if let Some(backoff) = &mut provision.backoff {
            match ack_wait {
                Some(ack_wait) => backoff[0] = ack_wait,
                None => provision.ack_wait = backoff[0],
            }
            backoff.truncate(provision.max_deliver.saturating_sub(1) as usize);
            if backoff.is_empty() {
                provision.backoff = None;
            }
        }
        if let Some(ack_wait) = ack_wait {
            provision.ack_wait = ack_wait;
        }
        if provision.discard == DiscardPolicy::New && provision.max_msgs == -1 && provision.max_bytes == -1 {
            return Err(invalid(
                "discard: new requires a maxMsgs or maxBytes limit; on an unlimited stream it never applies".into(),
            ));
        }
        Ok(provision)
    }
}

impl super::Worker {
    /// Creates `queue`'s work and dead streams and its work consumer, or rewrites them to
    /// `provision`, as `Broker\Nats::ensure()` does on a worker's first receive. A stream another
    /// queue owns is refused. A request that times out is retried, with jitter, as concurrent
    /// first provisioning of a replicated stream does until one worker wins.
    pub(crate) async fn provision(js: &Context, queue: &str, provision: &Provision) -> Result<PullConsumer> {
        let mut attempt = 0;
        loop {
            match provision_once(js, queue, provision).await {
                Err(Timeout::Yes(_)) if attempt + 1 < ATTEMPTS => {
                    // Full jitter over a doubling window, so workers that collided are not
                    // released together to collide again.
                    let window = BACKOFF.as_micros() as u64 * (1 << attempt);
                    let jitter = RandomState::new().hash_one(attempt) % (window + 1);
                    utopia_async::time::sleep(Duration::from_micros(jitter)).await;
                    attempt += 1;
                }
                Err(Timeout::Yes(error) | Timeout::No(error)) => return Err(error),
                Ok(consumer) => return Ok(consumer),
            }
        }
    }
}

/// A failed attempt, and whether it timed out, which is worth another.
enum Timeout {
    Yes(Error),
    No(Error),
}

/// `Broker\Nats::provisionOnce()`.
async fn provision_once(
    js: &Context,
    queue: &str,
    provision: &Provision,
) -> std::result::Result<PullConsumer, Timeout> {
    let work = format!("Q_{}", token(queue).to_uppercase());
    let dead = format!("{work}_DEAD");
    let subject = format!("q.{}", token(queue).to_lowercase());
    let identity = format!("{}:{NAMESPACE}:{queue}", NAMESPACE.len());

    // guardStreamName(): the dead stream's is the longer name.
    if dead.len() > MAX_STREAM_NAME {
        return Err(Timeout::No(invalid(format!(
            "NATS stream name \"{dead}\" exceeds JetStream's {MAX_STREAM_NAME}-byte limit; shorten queue \"{queue}\""
        ))));
    }
    match js.get_stream(&work).await {
        Ok(mut stream) => {
            let owner =
                stream.info().await.map_err(|error| Timeout::No(nats(error)))?.config.metadata.get(IDENTITY).cloned();
            if owner.as_ref().is_some_and(|owner| *owner != identity) {
                return Err(Timeout::No(invalid(format!(
                    "NATS stream \"{work}\" already belongs to queue \"{}\", not \"{identity}\"; rename one queue",
                    owner.unwrap_or_default()
                ))));
            }
        }
        Err(error) if matches!(error.kind(), GetStreamErrorKind::JetStream(e) if e.error_code() == ErrorCode::STREAM_NOT_FOUND) =>
            {}
        Err(error) if matches!(error.kind(), GetStreamErrorKind::Request) => return Err(Timeout::Yes(nats(error))),
        Err(error) => return Err(Timeout::No(nats(error))),
    }

    // A queue with a max age shorter than the duplicate window gets the shorter of the two:
    // JetStream refuses a window that outlives the messages.
    let duplicate_window =
        provision.max_age.map_or(provision.duplicate_window, |age| age.min(provision.duplicate_window));
    let metadata = HashMap::from([(IDENTITY.to_string(), identity.clone())]);
    ensure_stream(
        js,
        stream::Config {
            name: work.clone(),
            subjects: vec![format!("{subject}.normal")],
            description: Some(identity.clone()),
            retention: RetentionPolicy::WorkQueue,
            max_messages: provision.max_msgs,
            max_bytes: provision.max_bytes,
            max_message_size: provision.max_msg_size.unwrap_or(-1),
            max_age: provision.max_age.unwrap_or_default(),
            storage: StorageType::File,
            num_replicas: provision.replicas,
            discard: provision.discard,
            duplicate_window,
            metadata: metadata.clone(),
            ..Default::default()
        },
    )
    .await?;
    ensure_stream(
        js,
        stream::Config {
            name: dead,
            // The shared subject still holds dead letters from before each got its own, and a
            // message no worker could read is parked there.
            subjects: vec![format!("{subject}.dead"), format!("{subject}.dead.>")],
            description: Some(identity),
            retention: RetentionPolicy::WorkQueue,
            // Size limits are the work stream's backpressure, but a message it took must be
            // storable as a dead letter.
            max_message_size: provision.max_msg_size.unwrap_or(-1),
            max_age: provision.dead_max_age.unwrap_or_default(),
            storage: StorageType::File,
            num_replicas: provision.replicas,
            metadata,
            ..Default::default()
        },
    )
    .await?;

    let config = consumer::pull::Config {
        durable_name: Some(CONSUMER.into()),
        ack_policy: AckPolicy::Explicit,
        ack_wait: provision.ack_wait,
        // One past the budget: a rejection dead-letters on the last attempt itself, and the
        // spare is for a message whose every attempt died unacknowledged, dead-lettered on
        // arrival.
        max_deliver: i64::try_from(provision.max_deliver).unwrap_or(i64::MAX).saturating_add(1),
        filter_subject: format!("{subject}.normal"),
        max_waiting: provision.max_waiting.unwrap_or_default(),
        max_ack_pending: provision.max_ack_pending.unwrap_or_default(),
        metadata: HashMap::from([(SPARE_DELIVERY.to_string(), "1".to_string())]),
        backoff: provision.backoff.clone().unwrap_or_default(),
        ..Default::default()
    };
    js.create_consumer_on_stream(config, &work).await.map_err(|error| match error.kind() {
        ConsumerErrorKind::TimedOut => Timeout::Yes(nats(error)),
        _ => Timeout::No(nats(error)),
    })
}

/// `createOrUpdateStream()`: an update, or a create when there is nothing to update.
async fn ensure_stream(js: &Context, config: stream::Config) -> std::result::Result<(), Timeout> {
    let failed = |error: async_nats::jetstream::context::CreateStreamError| match error.kind() {
        CreateStreamErrorKind::TimedOut => Timeout::Yes(nats(error)),
        _ => Timeout::No(nats(error)),
    };
    match js.update_stream(&config).await {
        Ok(_) => Ok(()),
        Err(error)
            if matches!(error.kind(), CreateStreamErrorKind::NotFound)
                || matches!(error.kind(), CreateStreamErrorKind::JetStream(e) if e.error_code() == ErrorCode::STREAM_NOT_FOUND) =>
        {
            js.create_stream(config).await.map(|_| ()).map_err(failed)
        }
        Err(error) => Err(failed(error)),
    }
}

fn invalid(message: String) -> Error {
    Error::Dsn(message)
}

/// A number of seconds written plainly: no sign, spaces, units, infinity, or a value that
/// only reads as zero because it underflowed (`Broker\Nats::seconds()`).
fn seconds(name: &str, value: &str) -> Result<Duration> {
    let refused = || invalid(format!("{name} must be a number of seconds, got \"{value}\""));
    let plain = !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b));
    let parsed: f64 = value.parse().ok().filter(|_| plain && !value.starts_with('+')).ok_or_else(refused)?;
    let mantissa = value.to_lowercase().split('e').next().unwrap_or_default().trim_matches(['0', '.']).to_string();
    if !parsed.is_finite() || (parsed == 0.0 && !mantissa.is_empty()) {
        return Err(refused());
    }
    Duration::try_from_secs_f64(parsed).map_err(|_| refused())
}

/// A whole number, written without a sign or leading zeros.
fn count(name: &str, value: &str) -> Result<i64> {
    value
        .parse::<i64>()
        .ok()
        .filter(|n| *n >= 0 && n.to_string() == value)
        .ok_or_else(|| invalid(format!("{name} must be a whole number, got \"{value}\"")))
}

/// A stream limit: a positive count, or -1 for unlimited.
fn limit(name: &str, value: &str) -> Result<i64> {
    let refused = || invalid(format!("{name} must be a positive limit, or -1 for unlimited, got \"{value}\""));
    let n = value.parse::<i64>().ok().filter(|n| n.to_string() == value).ok_or_else(refused)?;
    if n == -1 || n > 0 { Ok(n) } else { Err(refused()) }
}

fn positive(name: &str, value: Duration) -> Result<Duration> {
    if value.is_zero() { Err(invalid(format!("{name} must be a positive number of seconds"))) } else { Ok(value) }
}

fn at_least(name: &str, value: i64, least: i64) -> Result<i64> {
    if value < least { Err(invalid(format!("{name} must be at least {least}, got {value}"))) } else { Ok(value) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(query: &str) -> Result<Provision> {
        Provision::from_dsn(&Dsn::parse(&format!("nats://nats:4222?{query}")).unwrap())
    }

    #[test]
    fn a_dsn_without_a_query_is_broker_nats_defaults() {
        assert_eq!(Provision::from_dsn(&Dsn::parse("nats://nats:4222").unwrap()).unwrap(), Provision::default());
    }

    #[test]
    fn the_backoff_and_ack_wait_are_coupled_as_dsn_arguments_couples_them() {
        let secs = Duration::from_secs;
        let tier = read("backoff=30,120,600&maxDeliver=5&replicas=3&deadMaxAge=604800").unwrap();
        assert_eq!(
            (tier.ack_wait, tier.backoff, tier.replicas),
            (secs(30), Some(vec![secs(30), secs(120), secs(600)]), 3)
        );
        assert_eq!(tier.dead_max_age, Some(secs(604_800)));

        let explicit = read("backoff=30,120&ackWait=10").unwrap();
        assert_eq!((explicit.ack_wait, explicit.backoff), (secs(10), Some(vec![secs(10), secs(120)])));

        let trimmed = read("backoff=10,60,300&maxDeliver=2").unwrap();
        assert_eq!(trimmed.backoff, Some(vec![secs(10)]));
        assert_eq!(read("backoff=10,60&maxDeliver=1").unwrap().backoff, None);
        assert_eq!(read("backoff=0.2").unwrap().backoff, Some(vec![secs(1)]), "a step under a second is a second");
        assert_eq!(read("deadMaxAge=0").unwrap().dead_max_age, None, "0 keeps dead letters");
    }

    #[test]
    fn what_dsn_arguments_refuses_is_refused() {
        for query in [
            "tier=t2",
            "maxDeliver=5&maxDeliver=6",
            "ackWait=30s",
            "ackWait=+30",
            "ackWait= 30",
            "ackWait=1e999",
            "ackWait=1e-999",
            "maxDeliver=4.9",
            "maxDeliver=05",
            "maxMsgs=0",
            "maxMsgs=-2",
            "discard=new",
            "discard=sometimes",
            "maxAckPending=0",
            "duplicateWindow=0",
        ] {
            assert!(read(query).is_err(), "{query} was read");
        }
        assert_eq!(read("maxMsgs=-1&maxBytes=1000&discard=new").unwrap().discard, DiscardPolicy::New);
        assert_eq!(
            read("ackWait=0e5").unwrap().ack_wait,
            Duration::from_secs(1),
            "a written zero is a zero, raised to 1 s"
        );
    }
}
