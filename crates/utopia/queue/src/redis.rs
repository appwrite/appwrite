//! A queue on Redis, as `Utopia\Queue\Broker\Redis` keeps it: the same keys, changed by the same
//! Lua scripts (`redis/`, copied from `Broker/Redis/`), so PHP and Rust workers can share it.

use std::borrow::Cow;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures_util::{StreamExt, stream};
use redis::aio::{ConnectionManager, ConnectionManagerConfig};
use redis::{Script, Value};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::adaptive::{HINT_IO_TIMEOUT, HINT_TTL, Hint};
use crate::consume::WAIT;
use crate::json::{self, Plain, Text};
use crate::{Delivery, Envelope, Error, Pull, Receipt, Result};

/// The namespace every Appwrite queue runs under (`Utopia\Queue\Queue`'s default).
const NAMESPACE: &str = "utopia-queue";
/// How long a claim lives without a heartbeat (`Broker\Redis::CLAIM_TTL`).
pub(crate) const CLAIM_TTL: Duration = Duration::from_secs(90);
/// How long a reservation waits to be claimed before a sweep returns it (`RESERVATION_GRACE`).
const RESERVATION_GRACE: u64 = 10;
/// How often one worker on the queue sweeps it (`REAP_INTERVAL`, the sweep lock's expiry).
const REAP_INTERVAL: Duration = Duration::from_secs(60);
/// The most claims one sweep requeues, and messages one receive takes (`REAP_LIMIT`).
pub(crate) const REAP_LIMIT: usize = 1_000;
/// How old a claim without a heartbeat must be before a sweep requeues it, in seconds: the
/// `reapAfter` appwrite's PHP workers construct `Broker\Redis` with.
const REAP_AFTER: i64 = 300;

macro_rules! script {
    ($name:literal) => {
        LazyLock::new(|| Script::new(include_str!(concat!("../redis/", $name, ".lua"))))
    };
}
static RESERVE: LazyLock<Script> = script!("reserve");
static CLAIM: LazyLock<Script> = script!("claim");
static SETTLE: LazyLock<Script> = script!("settle");
static EXTEND: LazyLock<Script> = script!("extend");
static EXPIRED: LazyLock<Script> = script!("expired");
static RECOVER: LazyLock<Script> = script!("recover");
static RECLAIM: LazyLock<Script> = script!("reclaim");
static ABANDON: LazyLock<Script> = script!("abandon");

/// How a claimed message is settled (`Broker\Redis::settle()`'s operations).
#[derive(Clone, Copy)]
pub(crate) enum Settle {
    Commit,
    Reject,
}

/// A stored envelope, with the attempts `retry()` and `reap()` count on it.
#[derive(Deserialize)]
struct Stored {
    #[serde(flatten)]
    envelope: Envelope,
    #[serde(default)]
    attempts: u64,
}

/// A claimed message's stored payload, as a sweep reads it to requeue it: the payload is kept as
/// the bytes it was written with.
#[derive(Deserialize)]
struct Job<T> {
    timestamp: i64,
    #[serde(default)]
    attempts: u64,
    payload: Option<T>,
}

fn job(stored: &[u8]) -> Option<Job<Text<'static>>> {
    fn kept<T: Into<Text<'static>>>(Job { timestamp, attempts, payload }: Job<T>) -> Job<Text<'static>> {
        Job { timestamp, attempts, payload: payload.map(Into::into) }
    }
    json::read::<Job<Box<RawValue>>>(stored).map(kept).or_else(|_| json::read::<Job<Plain>>(stored).map(kept)).ok()
}

/// `Broker\Redis::retryPayload()`: a fresh pid and timestamp, one more attempt.
#[derive(Serialize)]
struct Requeued<'a> {
    pid: String,
    queue: &'a str,
    timestamp: i64,
    payload: Text<'a>,
    attempts: u64,
}

pub(crate) struct Redis {
    /// Blocking pops only, as `Broker\Redis`'s `receive` connection: one would hold up every
    /// command queued behind it on a shared connection.
    receive: ConnectionManager,
    commands: ConnectionManager,
    queue: String,
    /// When this worker last tried to sweep the queue.
    swept: Mutex<Option<Instant>>,
}

impl Redis {
    pub(crate) async fn connect(dsn: &str, queue: &str) -> Result<Self> {
        let client = redis::Client::open(dsn)?;
        let config = ConnectionManagerConfig::new();
        // A blocking pop answers after up to WAIT.
        let receive =
            client.get_connection_manager_with_config(config.clone().set_response_timeout(Some(WAIT * 2))).await?;
        // A script runs to the end once sent: give it room on a busy server.
        let commands = client.get_connection_manager_with_config(config.set_response_timeout(Some(WAIT))).await?;
        Ok(Self { receive, commands, queue: queue.to_owned(), swept: Mutex::new(None) })
    }

    /// `{namespace}.{kind}.{queue}`.
    fn key(&self, kind: &str) -> String {
        format!("{NAMESPACE}.{kind}.{}", self.queue)
    }

    /// `{namespace}.{kind}.{queue}.{pid}`.
    fn message(&self, kind: &str, pid: &str) -> String {
        format!("{NAMESPACE}.{kind}.{}.{pid}", self.queue)
    }

    /// `Broker\Redis::receive()`: up to `max` messages, waiting at most `expires` for the first.
    /// The queue is swept first when it is due.
    pub(crate) async fn receive(&self, max: usize, expires: Duration) -> Result<Vec<Delivery>> {
        self.receive_with_parked(max, expires).await.map(|(deliveries, _)| deliveries)
    }

    async fn receive_with_parked(&self, max: usize, expires: Duration) -> Result<(Vec<Delivery>, usize)> {
        self.maintain().await;

        let token = token();
        let reservation = format!("{NAMESPACE}.reservations.{}.{token}", self.queue);
        let ready = self.key("queue");
        let incoming = self.key("incoming");
        let keys = [
            ready.clone(),
            self.key("reservations"),
            reservation.clone(),
            self.key("processing"),
            self.message("stats", "total"),
            self.message("stats", "processing"),
            incoming.clone(),
        ];
        let max = max.clamp(1, REAP_LIMIT);
        let mut receive = self.receive.clone();
        let mut batch: Vec<Vec<u8>> =
            RESERVE.key(&keys).arg(max).arg(RESERVATION_GRACE).invoke_async(&mut receive).await?;
        if batch.is_empty() && !expires.is_zero() {
            // Onto the queue's incoming list, which any receiver drains: a pop whose reply is
            // lost leaves its message there, not nowhere.
            let _: Option<Vec<u8>> = redis::cmd("BRPOPLPUSH")
                .arg(&ready)
                .arg(&incoming)
                .arg(expires.as_secs_f64())
                .query_async(&mut receive)
                .await?;
            batch = RESERVE.key(&keys).arg(max).arg(RESERVATION_GRACE).invoke_async(&mut receive).await?;
        }
        if batch.is_empty() {
            return Ok((Vec::new(), 0));
        }
        self.claim(batch, token, &reservation).await
    }

    /// `Broker\Redis::claim()`: the reserved messages become this worker's, each under the
    /// receive's token. One that is not an envelope is parked on the poison list and counted in
    /// the returned `parked` count so `pull` does not mistake poison entries for an empty queue.
    async fn claim(&self, batch: Vec<Vec<u8>>, token: String, reservation: &str) -> Result<(Vec<Delivery>, usize)> {
        let mut keys = vec![
            self.key("reservations"),
            reservation.to_owned(),
            self.key("processing"),
            self.message("stats", "total"),
            self.message("stats", "processing"),
            self.key("poison"),
            self.key("queue"),
        ];
        let mut claimed = Vec::new();
        let mut poison = Vec::new();
        let mut deliveries = Vec::new();
        let received = Instant::now();
        for raw in batch {
            let Ok(stored) = json::read::<Stored>(&raw) else {
                poison.push(raw);
                continue;
            };
            let pid = stored.envelope.pid.clone();
            keys.push(self.message("jobs", &pid));
            keys.push(self.message("claims", &pid));
            keys.push(self.message("owners", &pid));
            deliveries.push(Delivery {
                envelope: stored.envelope,
                attempts: stored.attempts,
                is_last_attempt: false,
                max_attempts: None,
                size: raw.len(),
                receipt: Receipt::Redis(token.clone()),
                received,
            });
            claimed.push(raw);
            claimed.push(pid.into_bytes());
        }
        let parked = poison.len();
        let mut invocation = CLAIM.key(keys);
        invocation.arg(CLAIM_TTL.as_secs()).arg(&token).arg(deliveries.len()).arg(claimed).arg(poison);
        let count: i64 = invocation.invoke_async(&mut self.commands.clone()).await?;
        // The reservation outlived its grace and went back on the queue, for any worker to take.
        if count == -1 {
            return Ok((Vec::new(), 0));
        }
        Ok((deliveries, parked))
    }

    /// The deliveries of one receive, open for up to WAIT. Parked poison messages yield `Ok(None)`
    /// so `consume` counts them toward the pull's requested batch size.
    pub(crate) fn pull(&self, room: usize) -> Pull<'_> {
        stream::once(self.receive_with_parked(room, WAIT))
            .flat_map(|received| {
                stream::iter(match received {
                    Ok((deliveries, parked)) => {
                        deliveries.into_iter().map(|d| Ok(Some(d))).chain((0..parked).map(|_| Ok(None))).collect()
                    }
                    Err(error) => vec![Err(error)],
                })
            })
            .boxed()
    }

    /// `Broker\Redis::settle()`: a commit drops the message, and a rejection leaves its pid on
    /// the failed list and its payload for `retry()`.
    pub(crate) async fn settle(&self, pid: &str, token: &str, settle: Settle) -> Result<()> {
        let (operation, outcome) = match settle {
            Settle::Commit => ("commit", "success"),
            Settle::Reject => ("reject", "failed"),
        };
        let keys = [
            self.message("claims", pid),
            self.message("jobs", pid),
            self.key("processing"),
            self.message("stats", "processing"),
            self.message("stats", outcome),
            self.key("failed"),
            self.message("owners", pid),
        ];
        // The last argument is the queue's job TTL: 0, a rejected payload is kept until retried.
        let results: Vec<Value> = SETTLE
            .key(&keys)
            .arg(token)
            .arg(pid)
            .arg(operation)
            .arg(0)
            .invoke_async(&mut self.commands.clone())
            .await?;
        match results.into_iter().next() {
            Some(Value::Int(1)) => Ok(()),
            Some(Value::ServerError(error)) => Err(Error::Redis(error.into())),
            _ => Err(Error::Lost),
        }
    }

    /// `Broker\Redis::extend()`: the claim lives another CLAIM_TTL, if it is still this worker's.
    pub(crate) async fn extend(&self, pid: &str, token: &str) -> Result<()> {
        let keys = [self.message("claims", pid), self.message("owners", pid)];
        let _: i64 =
            EXTEND.key(&keys).arg(CLAIM_TTL.as_secs()).arg(token).invoke_async(&mut self.commands.clone()).await?;
        Ok(())
    }

    /// Best-effort read of the queue's adaptive warm-start hint from Redis.
    pub(crate) async fn load_hint(&self) -> Option<Hint> {
        let mut conn = self.commands.clone();
        let key = self.key("adaptive");
        let raw: Option<Vec<u8>> =
            tokio::time::timeout(HINT_IO_TIMEOUT, redis::cmd("GET").arg(key).query_async(&mut conn))
                .await
                .ok()?
                .ok()?;
        serde_json::from_slice::<Hint>(&raw?).ok().filter(Hint::is_valid)
    }

    /// Best-effort write of the queue's adaptive warm-start hint to Redis with a short TTL.
    pub(crate) async fn save_hint(&self, hint: Hint) {
        let Ok(payload) = serde_json::to_vec(&hint) else {
            return;
        };
        let mut conn = self.commands.clone();
        let key = self.key("adaptive");
        let _: std::result::Result<std::result::Result<(), _>, _> = tokio::time::timeout(
            HINT_IO_TIMEOUT,
            redis::cmd("SET").arg(key).arg(payload).arg("EX").arg(HINT_TTL.as_secs()).query_async(&mut conn),
        )
        .await;
    }

    /// `Broker\Redis::maintain()`, at most once per REAP_INTERVAL from this worker: one worker on
    /// the queue in that interval returns reservations nobody claimed and requeues claims whose
    /// worker died. A sweep that fails is tried again in the next interval.
    async fn maintain(&self) {
        {
            let mut swept = self.swept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if swept.is_some_and(|swept| swept.elapsed() < REAP_INTERVAL) {
                return;
            }
            *swept = Some(Instant::now());
        }
        let _ = self.sweep().await;
    }

    async fn sweep(&self) -> Result<()> {
        let mut commands = self.commands.clone();
        // The lock's expiry schedules the next sweep across the fleet: it is never released.
        let locked: Option<String> = redis::cmd("SET")
            .arg(self.key("reap-lock"))
            .arg(now())
            .arg("NX")
            .arg("EX")
            .arg(REAP_INTERVAL.as_secs())
            .query_async(&mut commands)
            .await?;
        if locked.is_none() {
            return Ok(());
        }
        let registry = self.key("reservations");
        let expired: Vec<String> = EXPIRED.key(&registry).arg(REAP_LIMIT).invoke_async(&mut commands).await?;
        if !expired.is_empty() {
            let _: i64 = RECOVER
                .key(&registry)
                .key(self.key("queue"))
                .key(expired)
                .arg(REAP_LIMIT)
                .invoke_async(&mut commands)
                .await?;
        }
        self.reap(&mut commands).await
    }

    /// `Broker\Redis::reap()` as `maintain()` calls it: claims published longer than REAP_AFTER
    /// ago whose heartbeat has lapsed go back on the queue with one more attempt, at most
    /// REAP_LIMIT of them, examining at most twice that and carrying the position over to the
    /// next sweep.
    async fn reap(&self, commands: &mut ConnectionManager) -> Result<()> {
        let processing = self.key("processing");
        let size: i64 = redis::cmd("LLEN").arg(&processing).query_async(commands).await?;
        if size == 0 {
            return Ok(());
        }

        // Share progress across sweep winners. Retained entries count from the tail; remaining
        // entries bound the cycle so arrivals cannot delay wrapping.
        let cursor_key = self.key("reap-cursor");
        let cursor: Option<String> = redis::cmd("GET").arg(&cursor_key).query_async(commands).await?;
        let mut cursor = cursor.as_deref().unwrap_or_default().split(':').map(|part| part.parse::<i64>().unwrap_or(0));
        let (mut retained, mut remaining) = (cursor.next().unwrap_or(0), cursor.next().unwrap_or(0));
        if retained < 0 || retained >= size || remaining <= 0 {
            retained = 0;
            remaining = size;
        }
        remaining = remaining.min(size - retained);
        let length = (2 * REAP_LIMIT as i64).min(remaining).max(1);
        let start = (size - retained - length).max(0);
        let claims: Vec<String> =
            redis::cmd("LRANGE").arg(&processing).arg(start).arg(start + length - 1).query_async(commands).await?;

        let cutoff = now() - REAP_AFTER;
        let mut requeued = 0;
        for pid in claims.into_iter().rev() {
            if requeued >= REAP_LIMIT {
                break;
            }
            remaining -= 1;

            // Payload before owner: settlement deletes both, so a claim settled mid-sweep reads
            // as gone.
            let owner_key = self.message("owners", &pid);
            let claim_key = self.message("claims", &pid);
            let job_key = self.message("jobs", &pid);
            let stored: Option<Vec<u8>> = redis::cmd("GET").arg(&job_key).query_async(commands).await?;
            let owner: Option<String> = redis::cmd("GET").arg(&owner_key).query_async(commands).await?;
            let job = stored.as_deref().and_then(job);

            let Some(job) = job else {
                let Some(owner) = owner else {
                    let _: i64 = redis::cmd("LREM").arg(&processing).arg(1).arg(&pid).query_async(commands).await?;
                    continue;
                };
                // Owned, but nothing left to requeue: dropped unless its worker still heartbeats.
                let keys = [&owner_key, &claim_key, &job_key, &processing, &self.message("stats", "processing")];
                let abandoned: i64 = ABANDON.key(&keys).arg(&owner).arg(&pid).invoke_async(commands).await?;
                if abandoned == 0 {
                    retained += 1;
                }
                continue;
            };

            let heartbeat: bool = redis::cmd("EXISTS").arg(&claim_key).query_async(commands).await?;
            if job.timestamp > cutoff || heartbeat {
                retained += 1;
                continue;
            }

            // PHP's Message reads a missing payload as an empty array.
            let requeue = serde_json::to_vec(&Requeued {
                pid: crate::id::uniqid(),
                queue: &self.queue,
                timestamp: now(),
                payload: job.payload.unwrap_or_else(|| Text::Read(Cow::Owned(serde_json::json!([])))),
                attempts: job.attempts + 1,
            })
            .expect("an envelope serializes");
            let keys = [
                &owner_key,
                &claim_key,
                &job_key,
                &processing,
                &self.message("stats", "processing"),
                &self.key("queue"),
            ];
            let moved: i64 = RECLAIM
                .key(&keys)
                .arg(owner.unwrap_or_default())
                .arg(&pid)
                .arg(requeue)
                .arg(0)
                .invoke_async(commands)
                .await?;
            if moved == 1 {
                requeued += 1;
            } else {
                retained += 1;
            }
        }

        let _: () =
            redis::cmd("SET").arg(&cursor_key).arg(format!("{retained}:{remaining}")).query_async(commands).await?;
        Ok(())
    }
}

/// A receive's token: 16 random bytes in hex, as `bin2hex(random_bytes(16))`.
fn token() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the system's random source");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

#[cfg(test)]
mod tests {
    /// The scripts are `Broker\Redis`'s, copied: one that drifts from PHP's changes what a Rust
    /// worker does to a queue PHP workers share.
    #[test]
    fn runs_broker_redis_scripts() {
        let php =
            std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/queue/src/Broker/Redis"));
        let rust = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/redis"));
        for entry in std::fs::read_dir(rust).unwrap() {
            let name = entry.unwrap().file_name();
            assert_eq!(
                std::fs::read_to_string(rust.join(&name)).unwrap(),
                std::fs::read_to_string(php.join(&name)).unwrap(),
                "redis/{} differs from Broker/Redis/{0}",
                name.to_string_lossy(),
            );
        }
    }
}
