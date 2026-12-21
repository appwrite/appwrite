//! Where the scheduler's [`Claim`] lives: in process ([`MemoryStore`]) or shared through Redis
//! ([`RedisStore`]).

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use redis::aio::{ConnectionLike, ConnectionManager, ConnectionManagerConfig};
use redis::{AsyncCommands, RedisError, Script};
use time::OffsetDateTime;
use utopia_dsn::Dsn;

use crate::{Error, moment};

/// The scheduler's shared record: who leads, until when, how far coverage has been committed,
/// and how much of the source had been read when it got there.
///
/// Leadership and coverage share one lifecycle (the leader advances both on every commit), so
/// they share one record, and one compare-and-swap makes the commit fenced: a deposed leader's
/// late write no longer matches the stored token and cannot rewind coverage.
///
/// A store keeps moments to the microsecond.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    /// The holder's identity; empty when the claim was released.
    pub token: String,
    /// At or past this moment, any instance may take over.
    pub expires_at: OffsetDateTime,
    /// How far committed coverage reaches; `None` until the first commit.
    pub covered_until: Option<OffsetDateTime>,
    /// When the source was last read successfully before that coverage was committed: every
    /// schedule that existed then was known, so the coverage accounts for it; anything created
    /// later is owed its own.
    pub synced_until: Option<OffsetDateTime>,
}

impl Claim {
    /// A claim held by `token` until `expires_at`, with no coverage committed yet.
    pub fn new(token: impl Into<String>, expires_at: OffsetDateTime) -> Self {
        Self { token: token.into(), expires_at, covered_until: None, synced_until: None }
    }
}

/// Where the [`Claim`] lives. Back it with shared storage ([`RedisStore`], or a database row)
/// and replicas elect one dispatcher, a replacement resumes coverage where its predecessor
/// stopped, and a deposed leader's late commit is rejected instead of rewinding the watermark.
///
/// Implementations must make [`Store::swap`] atomic: on Redis a Lua script, on a database
/// `UPDATE … WHERE token = ?`.
pub trait Store: Send + Sync {
    /// The current claim, if any.
    fn load(&self) -> impl Future<Output = Result<Option<Claim>, Error>> + Send;

    /// Stores `next` only if the current record's token equals `expected` (`None`: no record
    /// exists yet). Returns whether the swap happened.
    fn swap(&self, expected: Option<&str>, next: &Claim) -> impl Future<Output = Result<bool, Error>> + Send;
}

impl<T: Store + ?Sized> Store for Arc<T> {
    /// The shared store's claim.
    fn load(&self) -> impl Future<Output = Result<Option<Claim>, Error>> + Send {
        (**self).load()
    }

    /// Swaps on the shared store.
    fn swap(&self, expected: Option<&str>, next: &Claim) -> impl Future<Output = Result<bool, Error>> + Send {
        (**self).swap(expected, next)
    }
}

/// In-process claim storage. Coverage and leadership survive ticks but not restarts, and only
/// schedulers sharing the store (through an `Arc`) contend; use shared storage in production.
///
/// ```
/// use time::macros::datetime;
/// use utopia_schedule::{Claim, MemoryStore, Store};
///
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// let store = MemoryStore::new();
/// assert!(store.swap(None, &Claim::new("leader", datetime!(2026-08-18 03:00 UTC))).await?);
/// assert!(!store.swap(None, &Claim::new("standby", datetime!(2026-08-18 04:00 UTC))).await?);
/// assert_eq!(store.load().await?.unwrap().token, "leader");
/// # Ok::<(), utopia_schedule::Error>(())
/// # })?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Default)]
pub struct MemoryStore {
    claim: Mutex<Option<Claim>>,
}

impl MemoryStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }
}

impl Store for MemoryStore {
    /// The claim in memory.
    async fn load(&self) -> Result<Option<Claim>, Error> {
        Ok(self.claim.lock().unwrap_or_else(|e| e.into_inner()).clone())
    }

    /// Replaces the claim when the held token is `expected`.
    async fn swap(&self, expected: Option<&str>, next: &Claim) -> Result<bool, Error> {
        let mut claim = self.claim.lock().unwrap_or_else(|e| e.into_inner());
        let swapped = claim.as_ref().map(|held| held.token.as_str()) == expected;
        if swapped {
            *claim = Some(next.clone());
        }
        Ok(swapped)
    }
}

/// The compare-and-swap: the comparison has to happen inside the script, or two instances could
/// both pass it.
static SWAP: LazyLock<Script> = LazyLock::new(|| Script::new(include_str!("../redis/swap.lua")));

/// Parsed Redis connection settings for [`RedisStore`], built from a `redis://`,
/// `redis-multiplexing://`, `rediss://`, or `tls://` DSN.
///
/// Understands Appwrite's `connectTimeout` and `readTimeout` query parameters (in seconds) and
/// strips query parameters that `redis-rs` does not accept. Passwords are redacted from `Debug`
/// output so credentials do not leak into logs.
#[derive(Clone, PartialEq, Eq)]
pub struct RedisConfig {
    /// Normalized `redis://` or `rediss://` URL ready for `redis::Client::open`.
    pub url: String,
    /// Optional TCP connect timeout parsed from `connectTimeout` (seconds).
    pub connect_timeout: Option<Duration>,
    /// Optional command response timeout parsed from `readTimeout` (seconds).
    pub response_timeout: Option<Duration>,
}

impl std::fmt::Debug for RedisConfig {
    /// Writes the normalized URL with any password redacted, plus timeouts.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let redacted = Dsn::parse(&self.url).map_or_else(|_| "<invalid>".to_owned(), |dsn| format!("{dsn:?}"));
        f.debug_struct("RedisConfig")
            .field("url", &redacted)
            .field("connect_timeout", &self.connect_timeout)
            .field("response_timeout", &self.response_timeout)
            .finish()
    }
}

impl RedisConfig {
    /// Parses a Redis DSN (`redis://`, `redis-multiplexing://`, `rediss://`, or `tls://`),
    /// extracting positive finite `connectTimeout` and `readTimeout` seconds and normalizing the
    /// URL for `redis-rs`.
    ///
    /// Error messages never quote the raw DSN so credentials cannot leak into logs.
    ///
    /// ```
    /// use std::time::Duration;
    /// use utopia_schedule::RedisConfig;
    ///
    /// let cfg = RedisConfig::parse("redis://locks:6379/2?readTimeout=0.5&connectTimeout=1.5")?;
    /// assert_eq!(cfg.url, "redis://locks:6379/2");
    /// assert_eq!(cfg.connect_timeout, Some(Duration::from_millis(1500)));
    /// assert_eq!(cfg.response_timeout, Some(Duration::from_millis(500)));
    /// # Ok::<(), utopia_schedule::Error>(())
    /// ```
    pub fn parse(dsn: &str) -> Result<Self, Error> {
        let parsed = Dsn::parse(dsn.trim()).map_err(|error| Error::Dsn(format!("invalid Redis DSN: {error}")))?;
        let scheme = match parsed.scheme().to_ascii_lowercase().as_str() {
            "redis" | "redis-multiplexing" => "redis",
            "rediss" | "tls" => "rediss",
            other => return Err(Error::Dsn(format!("unsupported Redis scheme '{other}'"))),
        };
        let host = parsed.host();
        if host.is_empty() {
            return Err(Error::Dsn("Redis DSN is missing host".to_owned()));
        }
        let port = parsed.port().unwrap_or(6379);
        let encode = |bytes: &[u8]| php_std::encoding::rawurlencode(bytes);
        let auth = match (parsed.user(), parsed.password()) {
            (None | Some(b""), None | Some(b"")) => String::new(),
            (None | Some(b""), Some(pass)) => format!(":{}@", encode(pass)),
            (Some(user), None | Some(b"")) => format!("{}@", encode(user)),
            (Some(user), Some(pass)) => format!("{}:{}@", encode(user), encode(pass)),
        };
        let path = String::from_utf8_lossy(parsed.path()).trim_matches('/').to_owned();
        let db_suffix = if path.is_empty() { String::new() } else { format!("/{path}") };

        let parse_timeout = |key: &str| -> Option<Duration> {
            let bytes = parsed.param(key).ok()??;
            let text = std::str::from_utf8(bytes).ok()?;
            let seconds: f64 = text.trim().parse().ok()?;
            if seconds.is_finite() && seconds > 0.0 { Duration::try_from_secs_f64(seconds).ok() } else { None }
        };

        Ok(Self {
            url: format!("{scheme}://{auth}{host}:{port}{db_suffix}"),
            connect_timeout: parse_timeout("connectTimeout"),
            response_timeout: parse_timeout("readTimeout"),
        })
    }
}

/// Claim storage in Redis: one hash per scheduler, replaced through a Lua compare-and-swap so
/// leadership and coverage move together or not at all.
///
/// The key carries no expiry, deliberately: a claim expires by its own `expiresAt` field, which
/// a successor reads to decide whether it may take over; a TTL would delete the watermark along
/// with the lease.
///
/// The record is the one `utopia-php/schedule` keeps (fields `token`, `expiresAt`,
/// `coveredUntil` and `syncedUntil`, moments as Unix seconds with six decimals), so schedulers
/// of both kinds can stand by for one another on the same key.
///
/// The connection is a [`ConnectionManager`] by default, which reconnects on the next command
/// when the connection drops. Every Redis error is returned ([`Error::Redis`]), a key holding
/// another type included.
#[derive(Clone)]
pub struct RedisStore<C = ConnectionManager> {
    connection: C,
    key: String,
}

impl RedisStore<ConnectionManager> {
    /// Opens a [`ConnectionManager`] from a pre-validated [`RedisConfig`] and binds it to `key`.
    pub async fn connect_config(config: &RedisConfig, key: impl Into<String>) -> Result<Self, Error> {
        let client = redis::Client::open(config.url.as_str())?;
        let mut manager_cfg = ConnectionManagerConfig::new();
        if let Some(timeout) = config.connect_timeout {
            manager_cfg = manager_cfg.set_connection_timeout(Some(timeout));
        }
        if let Some(timeout) = config.response_timeout {
            manager_cfg = manager_cfg.set_response_timeout(Some(timeout));
        }
        let connection = ConnectionManager::new_with_config(client, manager_cfg).await?;
        Ok(Self::new(connection, key))
    }

    /// Parses `dsn` via [`RedisConfig::parse`] and opens a [`RedisStore`] bound to `key`.
    pub async fn connect(dsn: &str, key: impl Into<String>) -> Result<Self, Error> {
        let config = RedisConfig::parse(dsn)?;
        Self::connect_config(&config, key).await
    }
}

impl<C> RedisStore<C> {
    /// The key `utopia-php/schedule` uses when none is given.
    pub const DEFAULT_KEY: &'static str = "utopia-schedule-claim";

    /// The claim kept in the hash at `key` (pass the full name: it is used verbatim inside the
    /// script).
    pub fn new(connection: C, key: impl Into<String>) -> Self {
        Self { connection, key: key.into() }
    }

    /// The hash's key.
    pub fn key(&self) -> &str {
        &self.key
    }
}

impl<C> std::fmt::Debug for RedisStore<C> {
    /// Writes the key.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RedisStore").field("key", &self.key).finish()
    }
}

/// Whether the connection had dropped under a command. It reopens on the next one (a Redis
/// restart, a proxy timeout or an idle reaper), so the store retries once and needs no reconnect
/// logic of its own.
fn dropped(error: &RedisError) -> bool {
    error.is_io_error() || error.is_connection_dropped()
}

/// The moment the record holds in `field`: `None` when the field is missing or empty.
fn read(record: &HashMap<String, String>, field: &'static str) -> Result<Option<OffsetDateTime>, Error> {
    match record.get(field).filter(|text| !text.is_empty()) {
        Some(text) => match moment::parse(text) {
            Some(moment) => Ok(Some(moment)),
            None => Err(Error::Claim { field, value: text.clone() }),
        },
        None => Ok(None),
    }
}

impl<C: ConnectionLike + Clone + Send + Sync> Store for RedisStore<C> {
    /// `HGETALL`: `None` without a token and an expiry.
    async fn load(&self) -> Result<Option<Claim>, Error> {
        let mut connection = self.connection.clone();
        let mut record: HashMap<String, String> = match connection.hgetall(&self.key).await {
            Err(error) if dropped(&error) => connection.hgetall(&self.key).await?,
            record => record?,
        };

        let (Some(token), Some(expires_at)) = (record.remove("token"), read(&record, "expiresAt")?) else {
            return Ok(None);
        };
        Ok(Some(Claim {
            token,
            expires_at,
            covered_until: read(&record, "coveredUntil")?,
            synced_until: read(&record, "syncedUntil")?,
        }))
    }

    /// The Lua compare-and-swap.
    async fn swap(&self, expected: Option<&str>, next: &Claim) -> Result<bool, Error> {
        let mut connection = self.connection.clone();
        // An empty token is a released claim, so "no record at all" has its own flag rather than
        // an empty expected value.
        let mut swap = SWAP.key(&self.key);
        swap.arg(if expected.is_none() { "1" } else { "0" })
            .arg(expected.unwrap_or_default())
            .arg(&next.token)
            .arg(moment::text(next.expires_at))
            .arg(next.covered_until.map(moment::text).unwrap_or_default())
            .arg(next.synced_until.map(moment::text).unwrap_or_default());
        let swapped: i64 = match swap.invoke_async(&mut connection).await {
            Err(error) if dropped(&error) => swap.invoke_async(&mut connection).await?,
            swapped => swapped?,
        };
        Ok(swapped == 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redis_config_parses_schemes_credentials_db_and_timeouts() {
        let cfg = RedisConfig::parse(
            "redis://user:p%40ss@locks.internal:6380/3?readTimeout=0.5&connectTimeout=1.25&persistent=1",
        )
        .unwrap();
        assert_eq!(cfg.url, "redis://user:p%40ss@locks.internal:6380/3");
        assert_eq!(cfg.connect_timeout, Some(Duration::from_millis(1250)));
        assert_eq!(cfg.response_timeout, Some(Duration::from_millis(500)));
        let debug = format!("{cfg:?}");
        assert!(!debug.contains("p%40ss"), "Debug must redact password: {debug}");

        let tls = RedisConfig::parse("tls://:secret@redis.cloud?readTimeout=-1&connectTimeout=0").unwrap();
        assert_eq!(tls.url, "rediss://:secret@redis.cloud:6379");
        assert_eq!(tls.connect_timeout, None);
        assert_eq!(tls.response_timeout, None);

        let mux = RedisConfig::parse("redis-multiplexing://locks:6379?readTimeout=0.1").unwrap();
        assert_eq!(mux.url, "redis://locks:6379");
        assert_eq!(mux.response_timeout, Some(Duration::from_millis(100)));

        assert!(matches!(RedisConfig::parse("mysql://db:3306/appwrite"), Err(Error::Dsn(_))));
        assert!(matches!(RedisConfig::parse("not-a-dsn"), Err(Error::Dsn(_))));
    }
}
