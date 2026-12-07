//! Where the scheduler's [`Claim`] lives: in process ([`MemoryStore`]) or
//! shared through Redis ([`RedisStore`]).

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, LazyLock, Mutex};

use php_std::format::str_to_float;
use redis::aio::{ConnectionLike, ConnectionManager};
use redis::{AsyncCommands, RedisError, Script};

use crate::Error;
use crate::moment::fixed;

/// The scheduler's shared record: who leads, until when, how far coverage
/// has been committed, and how much of the source had been read when it got
/// there.
///
/// Leadership and coverage share one lifecycle (the leader advances both on
/// every commit), so they share one record, and one compare-and-swap makes
/// the commit fenced: a deposed leader's late write no longer matches the
/// stored token and cannot rewind coverage.
///
/// Every moment is Unix seconds with microsecond precision, the unit
/// [`Clock`](crate::Clock) works in.
///
/// PHP: `Utopia\Schedule\Claim`.
#[derive(Debug, Clone, PartialEq)]
pub struct Claim {
    /// The holder's identity; empty when the claim was released.
    pub token: String,
    /// At or past this moment, any instance may take over.
    pub expires_at: f64,
    /// How far committed coverage reaches; `None` until the first commit.
    pub covered_until: Option<f64>,
    /// When the source was last read successfully before that coverage was
    /// committed: every schedule that existed then was known, so the
    /// coverage accounts for it; anything created later is owed its own.
    pub synced_until: Option<f64>,
}

impl Claim {
    /// A claim held by `token` until `expires_at`.
    ///
    /// PHP: `new Claim($token, $expiresAt, $coveredUntil, $syncedUntil)`.
    pub fn new(
        token: impl Into<String>,
        expires_at: f64,
        covered_until: Option<f64>,
        synced_until: Option<f64>,
    ) -> Self {
        Self { token: token.into(), expires_at, covered_until, synced_until }
    }
}

/// Where the [`Claim`] lives. Back it with shared storage ([`RedisStore`],
/// or a database row) and replicas elect one dispatcher, a replacement
/// resumes coverage where its predecessor stopped, and a deposed leader's
/// late commit is rejected instead of rewinding the watermark.
///
/// Implementations must make [`Store::swap`] atomic: on Redis a Lua script,
/// on a database `UPDATE … WHERE token = ?`.
///
/// PHP: `Utopia\Schedule\Store`.
pub trait Store: Send + Sync {
    /// The current claim, if any.
    ///
    /// PHP: `load()`.
    fn load(&self) -> impl Future<Output = Result<Option<Claim>, Error>> + Send;

    /// Stores `next` only if the current record's token equals `expected`
    /// (`None`: no record exists yet). Returns whether the swap happened.
    ///
    /// PHP: `swap()`.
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

/// In-process claim storage. Coverage and leadership survive ticks but not
/// restarts, and only schedulers sharing the store (through an `Arc`)
/// contend; use shared storage in production.
///
/// ```
/// use utopia_schedule::{Claim, MemoryStore, Store};
///
/// # utopia_async::Builder::current_thread().build()?.block_on(async {
/// let store = MemoryStore::new();
/// assert!(store.swap(None, &Claim::new("leader", 100.5, None, None)).await?);
/// assert!(!store.swap(None, &Claim::new("standby", 200.0, None, None)).await?);
/// assert_eq!(store.load().await?.unwrap().token, "leader");
/// # Ok::<(), utopia_schedule::Error>(())
/// # })?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// ```php
/// use Utopia\Schedule\Claim;
/// use Utopia\Schedule\Store\Memory;
///
/// $store = new Memory();
/// var_dump($store->swap(null, new Claim('leader', 100.5, null))); // bool(true)
/// var_dump($store->swap(null, new Claim('standby', 200.0, null))); // bool(false)
/// echo $store->load()->token, "\n"; // leader
/// ```
///
/// PHP: `Utopia\Schedule\Store\Memory`.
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

/// The compare-and-swap `Utopia\Schedule\Store\Redis` runs: the comparison has
/// to happen inside the script, or two instances could both pass it.
static SWAP: LazyLock<Script> = LazyLock::new(|| Script::new(include_str!("../redis/swap.lua")));

/// Claim storage in Redis: one hash per scheduler, replaced through a Lua
/// compare-and-swap so leadership and coverage move together or not at all.
///
/// The key carries no expiry, deliberately: a claim expires by its own
/// `expiresAt` field, which a successor reads to decide whether it may take
/// over; a TTL would delete the watermark along with the lease. Moments are
/// written as fixed six-decimal text and read back as PHP reads them, so
/// both runtimes share one record and a Rust scheduler can stand by for a
/// PHP one (or take over from it).
///
/// The connection is a [`ConnectionManager`] by default, which reconnects
/// on the next command when the connection drops.
///
/// Every Redis error is returned ([`Error::Redis`]), a key holding another
/// type included; phpredis reports that one as "no claim" and "not swapped",
/// which leaves a scheduler standing by forever without saying why.
///
/// PHP: `Utopia\Schedule\Store\Redis`.
#[derive(Clone)]
pub struct RedisStore<C = ConnectionManager> {
    connection: C,
    key: String,
}

impl<C> RedisStore<C> {
    /// The claim kept in the hash at `key` (pass the full name: it is used
    /// verbatim inside the script).
    ///
    /// PHP: `new Redis($redis, $key)`; PHP's default key is
    /// `utopia-schedule-claim` ([`RedisStore::DEFAULT_KEY`]).
    pub fn new(connection: C, key: impl Into<String>) -> Self {
        Self { connection, key: key.into() }
    }

    /// The key PHP uses when none is given.
    pub const DEFAULT_KEY: &'static str = "utopia-schedule-claim";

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

/// Whether the connection had dropped under a command. It reopens on the next
/// one (a Redis restart, a proxy timeout or an idle reaper), as phpredis
/// reconnects, so the store retries once and needs no reconnect logic of its
/// own.
fn dropped(error: &RedisError) -> bool {
    error.is_io_error() || error.is_connection_dropped()
}

/// A moment as the hash holds it: fixed six-decimal text, empty for none.
fn field(moment: Option<f64>) -> Vec<u8> {
    moment.map(fixed).unwrap_or_default()
}

impl<C: ConnectionLike + Clone + Send + Sync> Store for RedisStore<C> {
    /// `HGETALL`: `None` without a token and an expiry.
    async fn load(&self) -> Result<Option<Claim>, Error> {
        let mut connection = self.connection.clone();
        let mut record: HashMap<String, Vec<u8>> = match connection.hgetall(&self.key).await {
            Err(error) if dropped(&error) => connection.hgetall(&self.key).await?,
            record => record?,
        };

        let (Some(token), Some(expires_at)) = (record.remove("token"), record.get("expiresAt")) else {
            return Ok(None);
        };
        // Read as PHP's `(float)` reads them, so both runtimes share one record.
        let moment = |name: &str| record.get(name).filter(|text| !text.is_empty()).map(|text| str_to_float(text));
        Ok(Some(Claim {
            token: String::from_utf8_lossy(&token).into_owned(),
            expires_at: str_to_float(expires_at),
            covered_until: moment("coveredUntil"),
            synced_until: moment("syncedUntil"),
        }))
    }

    /// The Lua compare-and-swap.
    async fn swap(&self, expected: Option<&str>, next: &Claim) -> Result<bool, Error> {
        let mut connection = self.connection.clone();
        // An empty token is a released claim, so "no record at all" has its
        // own flag rather than an empty expected value.
        let mut swap = SWAP.key(&self.key);
        swap.arg(if expected.is_none() { "1" } else { "0" })
            .arg(expected.unwrap_or_default())
            .arg(&next.token)
            .arg(fixed(next.expires_at))
            .arg(field(next.covered_until))
            .arg(field(next.synced_until));
        let swapped: i64 = match swap.invoke_async(&mut connection).await {
            Err(error) if dropped(&error) => swap.invoke_async(&mut connection).await?,
            swapped => swapped?,
        };
        Ok(swapped == 1)
    }
}
