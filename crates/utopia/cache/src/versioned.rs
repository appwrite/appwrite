//! Opaque versions and purge tombstones, shared by the Redis-protocol
//! adapters ([`crate::Redis`], [`crate::Multiplexing`]).
//!
//! Each key carries a version in a reserved field of its own hash: a random
//! identity replaced by every write and dropped by every purge, so a version
//! is never reused, even after the key is evicted. A reader captures it
//! before reading the source of truth ([`crate::Cache::lease`]) and presents
//! it when saving; the save lands only if nothing wrote or purged the key in
//! between. An optional grace window also refuses saves for a while after a
//! purge (the tombstone). Every script touches one key, so they stay correct
//! on Redis Cluster.
//!
//! PHP: `Utopia\Cache\Adapter\Redis\Versioned`. The zero-window purge and lease
//! scripts share PHP's script cache. With grace enabled Rust also expires the
//! marker so keys that are never read again do not accumulate.

use std::future::Future;

use crate::resp::Reply;
use crate::{Codec, Envelope, Error, Result, Snapshot};

/// Reserved field holding a key's version. Not usable as a cache field.
pub const VERSION_FIELD: &str = "__utopia_version__";

/// Reserved field holding the post-purge deadline (epoch microseconds)
/// before which conditional saves are refused. Not usable as a cache field.
pub const TOMBSTONE_FIELD: &str = "__utopia_tomb__";

// Keep the default purge byte-identical to PHP, including its script digest.
macro_rules! purge_script {
    ($expiry:literal) => {
        concat!(
            "local removed = 0
if ARGV[1] == '' then
    removed = redis.call('HLEN', KEYS[1])
        - redis.call('HEXISTS', KEYS[1], '__utopia_version__')
        - redis.call('HEXISTS', KEYS[1], '__utopia_tomb__')
    redis.call('DEL', KEYS[1])
else
    removed = redis.call('HDEL', KEYS[1], ARGV[1])
    redis.call('HDEL', KEYS[1], '__utopia_version__')
end
local window = tonumber(ARGV[2])
if window > 0 then
    local t = redis.call('TIME')
    redis.call('HSET', KEYS[1], '__utopia_tomb__', tonumber(t[1]) * 1000000 + tonumber(t[2]) + window * 1000)
",
            $expiry,
            "end
return removed"
        )
    };
}

/// Drops the whole key (`ARGV[1]` empty) or field `ARGV[1]` and the version,
/// and stamps the tombstone (`ARGV[2]` = grace window, ms). Returns the value
/// fields removed.
pub const LUA_PURGE: &str = purge_script!("");

// Expire the entire marker-only hash, including any lease taken during grace.
// When siblings survive a field purge, Redis 7.4+ can expire just the field.
// A shorter key TTL would erase even a field with its own expiry. Keep a
// longer TTL, and bound persistent hashes on servers without field expiry.
const LUA_PURGE_WITH_EXPIRY: &str = purge_script!(
    "    if ARGV[1] == '' or redis.call('HLEN', KEYS[1]) == 1 then
        redis.call('PEXPIRE', KEYS[1], ARGV[2])
    else
        local expiry = redis.pcall('HPEXPIRE', KEYS[1], ARGV[2], 'FIELDS', 1, '__utopia_tomb__')
        local ttl = redis.call('PTTL', KEYS[1])
        if (ttl >= 0 and ttl < window) or (expiry.err and ttl == -1) then
            redis.call('PEXPIRE', KEYS[1], ARGV[2])
        end
    end
"
);

/// The key's version, created from `ARGV[1]` when it has none, and the value
/// of field `ARGV[2]` (none when empty).
pub const LUA_VERSION: &str = "local version = redis.call('HGET', KEYS[1], '__utopia_version__')
if version == false then
    version = ARGV[1]
    redis.call('HSET', KEYS[1], '__utopia_version__', version)
end
local value = false
if ARGV[2] ~= '' then value = redis.call('HGET', KEYS[1], ARGV[2]) end
return {version, value}";

/// The key's version (none when it has none, which this never creates) and the value of field
/// `ARGV[1]` (none when empty).
pub const LUA_PEEK: &str = "local version = redis.call('HGET', KEYS[1], '__utopia_version__')
local value = false
if ARGV[1] ~= '' then value = redis.call('HGET', KEYS[1], ARGV[1]) end
return {version, value}";

/// Writes field `ARGV[2]` = `ARGV[3]` and version `ARGV[4]` only when the
/// version is `ARGV[1]` and the key is past its tombstone (`ARGV[5]` = grace
/// window, ms).
pub const LUA_COMPARE_AND_SWAP: &str =
    "if redis.call('HGET', KEYS[1], '__utopia_version__') ~= ARGV[1] then return 0 end
local deadline = tonumber(redis.call('HGET', KEYS[1], '__utopia_tomb__'))
local window = tonumber(ARGV[5])
if deadline ~= nil and window > 0 then
    local t = redis.call('TIME')
    local now = tonumber(t[1]) * 1000000 + tonumber(t[2])
    if now < deadline and deadline - now <= window * 1000 then return 0 end
    redis.call('HDEL', KEYS[1], '__utopia_tomb__')
end
redis.call('HSET', KEYS[1], ARGV[2], ARGV[3], '__utopia_version__', ARGV[4])
return 1";

/// A follower only needs to know whether waiting can help. Use Redis time
/// and the same window bounds as LUA_COMPARE_AND_SWAP without changing the key.
const LUA_REFILL_BLOCKED: &str = "local deadline = tonumber(redis.call('HGET', KEYS[1], '__utopia_tomb__'))
if deadline == nil then return 0 end
local t = redis.call('TIME')
local now = tonumber(t[1]) * 1000000 + tonumber(t[2])
if now < deadline and deadline - now <= tonumber(ARGV[1]) * 1000 then return 1 end
return 0";

#[cfg(feature = "redis")]
pub(crate) async fn refill_blocked<T: Transport>(transport: &T, grace_ms: i64, key: &str) -> Result<bool> {
    if grace_ms <= 0 {
        return Ok(false);
    }
    let window = grace_ms.to_string();
    Ok(run(transport, LUA_REFILL_BLOCKED, key, &[window.as_bytes()]).await?.truthy())
}

/// Whether `field` is one of the reserved fields.
pub fn is_reserved(field: &str) -> bool {
    field == TOMBSTONE_FIELD || field == VERSION_FIELD
}

/// A fresh version: 16 random bytes in hex.
///
/// PHP: `bin2hex(random_bytes(16))`.
pub fn fresh() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("random bytes");
    hex::encode(bytes)
}

/// The SHA-1 digest Redis identifies a script by (memoized for the scripts above).
pub fn script_sha(script: &str) -> std::borrow::Cow<'static, str> {
    use std::sync::OnceLock;
    static SHAS: OnceLock<[String; 5]> = OnceLock::new();
    let scripts = [LUA_PURGE, LUA_PURGE_WITH_EXPIRY, LUA_VERSION, LUA_COMPARE_AND_SWAP, LUA_REFILL_BLOCKED];
    let shas = SHAS.get_or_init(|| scripts.map(sha1_hex));
    match scripts.iter().position(|s| std::ptr::eq(*s, script) || *s == script) {
        Some(i) => std::borrow::Cow::Borrowed(shas[i].as_str()),
        None => std::borrow::Cow::Owned(sha1_hex(script)),
    }
}

fn sha1_hex(script: &str) -> String {
    use sha1::{Digest, Sha1};
    hex::encode(Sha1::digest(script.as_bytes()))
}

/// How a Redis-protocol adapter runs the scripts.
#[cfg_attr(not(feature = "redis"), allow(dead_code))]
pub(crate) trait Transport: Send + Sync {
    /// `EVALSHA sha 1 key args...`; [`Error::NoScript`] when the server has
    /// no script for `sha`. A server error reply is `Ok(Reply::Error)`.
    fn eval_sha(&self, sha: &str, key: &str, args: &[&[u8]]) -> impl Future<Output = Result<Reply>> + Send;
    /// `EVAL script 1 key args...`.
    fn eval(&self, script: &str, key: &str, args: &[&[u8]]) -> impl Future<Output = Result<Reply>> + Send;
}

/// Runs a script by digest, resending the body once on `NOSCRIPT`.
#[cfg_attr(not(feature = "redis"), allow(dead_code))]
pub(crate) async fn run<T: Transport>(transport: &T, script: &str, key: &str, args: &[&[u8]]) -> Result<Reply> {
    match transport.eval_sha(&script_sha(script), key, args).await {
        Err(Error::NoScript(_)) => transport.eval(script, key, args).await,
        other => other,
    }
}

/// The version and the raw value of field `field` (none when empty).
#[cfg_attr(not(feature = "redis"), allow(dead_code))]
async fn snapshot<T: Transport>(
    transport: &T,
    key: &str,
    field: &str,
    failure: &str,
) -> Result<(String, Option<Vec<u8>>)> {
    let fresh = fresh();
    let reply = run(transport, LUA_VERSION, key, &[fresh.as_bytes(), field.as_bytes()]).await?;
    let unavailable = || Error::Unavailable { message: failure.to_owned(), previous: None };
    let Reply::Array(items) = reply else { return Err(unavailable()) };
    let mut items = items.into_iter();
    let version = match items.next() {
        Some(Reply::Str(version)) => String::from_utf8_lossy(&version).into_owned(),
        _ => return Err(unavailable()),
    };
    let value = match items.next() {
        Some(Reply::Str(value)) => Some(value),
        _ => None,
    };
    Ok((version, value))
}

/// PHP: `getVersion`.
#[cfg_attr(not(feature = "redis"), allow(dead_code))]
pub(crate) async fn version<T: Transport>(transport: &T, key: &str) -> Result<String> {
    Ok(snapshot(transport, key, "", "Unable to obtain cache version").await?.0)
}

/// [`load_versioned`] without creating a version: `None` when the key has none.
#[cfg_attr(not(feature = "redis"), allow(dead_code))]
pub(crate) async fn peek_versioned<T: Transport, C: Codec>(
    transport: &T,
    envelope: &Envelope<C>,
    key: &str,
) -> Result<Option<Snapshot>> {
    let reply = run(transport, LUA_PEEK, key, &[key.as_bytes()]).await?;
    let unavailable = || Error::Unavailable { message: "Unable to read cache snapshot".to_owned(), previous: None };
    let Reply::Array(items) = reply else { return Err(unavailable()) };
    let mut items = items.into_iter();
    let version = match items.next() {
        Some(Reply::Str(version)) => String::from_utf8_lossy(&version).into_owned(),
        Some(Reply::Nil) | None => return Ok(None),
        _ => return Err(unavailable()),
    };
    let value = match items.next() {
        Some(Reply::Str(stored)) => envelope.decode(&stored, i64::MAX, crate::adapter::now()),
        _ => None,
    };
    Ok(Some(Snapshot { version, value }))
}

/// PHP: `loadVersioned`.
#[cfg_attr(not(feature = "redis"), allow(dead_code))]
pub(crate) async fn load_versioned<T: Transport, C: Codec>(
    transport: &T,
    envelope: &Envelope<C>,
    key: &str,
) -> Result<Snapshot> {
    let (version, stored) = snapshot(transport, key, key, "Unable to read cache snapshot").await?;
    let value = stored.and_then(|stored| envelope.decode(&stored, i64::MAX, crate::adapter::now()));
    Ok(Snapshot { version, value })
}

/// PHP: `compareAndSwap`, over a value already encoded (an envelope, or
/// bytes as they are). `Some(version)` committed, `None` on a conflict.
#[cfg_attr(not(feature = "redis"), allow(dead_code))]
pub(crate) async fn compare_and_swap<T: Transport>(
    transport: &T,
    grace_ms: i64,
    key: &str,
    value: &[u8],
    hash: &str,
    version: &str,
) -> Result<Option<String>> {
    let next = fresh();
    let window = grace_ms.to_string();
    let args: [&[u8]; 5] = [version.as_bytes(), hash.as_bytes(), value, next.as_bytes(), window.as_bytes()];
    Ok(run(transport, LUA_COMPARE_AND_SWAP, key, &args).await?.truthy().then_some(next))
}

/// The field a conditional write targets: `hash`, or the key when `hash` is
/// `""`. Unlike a save, `"0"` is a field of its own.
///
/// PHP: `$hash === '' ? $key : $hash`.
#[cfg_attr(not(feature = "redis"), allow(dead_code))]
pub(crate) fn cas_field<'a>(key: &'a str, hash: &'a str) -> &'a str {
    if hash.is_empty() { key } else { hash }
}

/// PHP: `purge`.
#[cfg_attr(not(feature = "redis"), allow(dead_code))]
pub(crate) async fn purge<T: Transport>(transport: &T, grace_ms: i64, key: &str, hash: &str) -> Result<bool> {
    if is_reserved(hash) {
        return Ok(false);
    }
    // Leave room for Redis to add the server timestamp to a relative expiry.
    let window = grace_ms.min(i64::MAX / 2).to_string();
    let script = if grace_ms > 0 { LUA_PURGE_WITH_EXPIRY } else { LUA_PURGE };
    Ok(run(transport, script, key, &[hash.as_bytes(), window.as_bytes()]).await?.truthy())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The digests of PHP's script bodies: a changed byte would miss the
    /// script cache PHP fills and diverge from PHP's behaviour.
    #[test]
    fn scripts_are_php_byte_for_byte() {
        assert_eq!(script_sha(LUA_PURGE), "e1c6e9f3fb92dc5ea642b0c11358961ca0585653");
        assert_eq!(script_sha(LUA_VERSION), "ebdcc36fc2ddd9b5deccb4001a45ccd9147ffe47");
        assert_eq!(script_sha(LUA_COMPARE_AND_SWAP), "03ff979ecad7a9dd6182bc86255115ca108075d3");
    }

    #[test]
    fn versions_are_fresh_hex() {
        let (a, b) = (fresh(), fresh());
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
    }

    #[cfg(feature = "redis")]
    #[utopia_async::test]
    async fn purge_markers_expire_without_a_refill() {
        use crate::{Adapter, Redis};
        use php_std::Value;

        let Ok(url) = std::env::var("UTOPIA_CACHE_REDIS") else { return };
        let mut connection = redis::Client::open(url).unwrap().get_connection_manager().await.unwrap();
        let cache = Redis::new(connection.clone()).with_lease_grace_window(500);
        let keys = [fresh(), fresh(), fresh()];
        let value = Value::from("fresh");
        for (key, field) in keys.iter().zip(["", "row", "missing"]) {
            if field != "missing" {
                assert!(cache.save(key, &value, "row", 60).await.unwrap());
            }
            assert_eq!(cache.purge(key, field).await.unwrap(), field != "missing");
            let ttl = redis::cmd("PTTL").arg(key).query_async::<i64>(&mut connection).await.unwrap();
            assert!((1..=500).contains(&ttl), "marker TTL was {ttl}");
        }
        let version = cache.version(&keys[0]).await.unwrap();
        assert!(cache.compare_and_swap(&keys[0], &value, "row", &version).await.unwrap().is_none());
        utopia_async::sleep(std::time::Duration::from_millis(550)).await;
        for key in keys {
            assert!(!redis::cmd("EXISTS").arg(&key).query_async::<bool>(&mut connection).await.unwrap());
            let version = cache.version(&key).await.unwrap();
            assert!(cache.compare_and_swap(&key, &value, "row", &version).await.unwrap().is_some());
            assert_eq!(cache.load(&key, 60, "row").await.unwrap(), Some(value.clone()));
            assert_eq!(redis::cmd("PTTL").arg(&key).query_async::<i64>(&mut connection).await.unwrap(), -1);
            redis::cmd("DEL").arg(&key).query_async::<()>(&mut connection).await.unwrap();
        }
    }

    #[cfg(feature = "redis")]
    #[utopia_async::test]
    async fn field_purge_expires_the_marker_and_preserves_longer_cache_ttls() {
        use crate::{Adapter, Redis};
        use php_std::Value;

        let Ok(url) = std::env::var("UTOPIA_CACHE_REDIS") else { return };
        let mut connection = redis::Client::open(url).unwrap().get_connection_manager().await.unwrap();
        let cache = Redis::new(connection.clone()).with_lease_grace_window(100);
        let key = fresh();
        let persistent = fresh();
        let value = Value::from("other");
        assert!(cache.save(&persistent, &value, "other", 0).await.unwrap());
        assert!(!cache.purge(&persistent, "missing").await.unwrap());
        assert!(cache.save(&key, &value, "other", 60).await.unwrap());
        assert!(!cache.purge(&key, "missing").await.unwrap());
        assert!(cache.refill_blocked(&key).await.unwrap());
        utopia_async::sleep(std::time::Duration::from_millis(150)).await;
        assert!(
            !redis::cmd("HEXISTS")
                .arg(&persistent)
                .arg(TOMBSTONE_FIELD)
                .query_async::<bool>(&mut connection)
                .await
                .unwrap()
        );
        assert!(!cache.refill_blocked(&key).await.unwrap());
        assert_eq!(cache.load(&key, 60, "other").await.unwrap(), Some(value));
        let ttl = redis::cmd("PTTL").arg(&key).query_async::<i64>(&mut connection).await.unwrap();
        assert!((1..=60_000).contains(&ttl));
        redis::cmd("DEL").arg(&persistent).arg(&key).query_async::<()>(&mut connection).await.unwrap();
    }

    #[cfg(feature = "redis")]
    #[utopia_async::test]
    async fn a_short_hash_ttl_cannot_end_grace_early() {
        use crate::{Adapter, Redis};
        use php_std::Value;

        let Ok(url) = std::env::var("UTOPIA_CACHE_REDIS") else { return };
        let mut connection = redis::Client::open(url).unwrap().get_connection_manager().await.unwrap();
        let cache = Redis::new(connection.clone()).with_lease_grace_window(2000);
        let key = fresh();
        let value = Value::from("old");
        assert!(cache.save(&key, &value, "other", 1).await.unwrap());
        assert!(cache.save(&key, &value, "row", 1).await.unwrap());
        assert!(cache.purge(&key, "row").await.unwrap());
        let ttl = redis::cmd("PTTL").arg(&key).query_async::<i64>(&mut connection).await.unwrap();
        assert!((1001..=2000).contains(&ttl));
        utopia_async::sleep(std::time::Duration::from_millis(1050)).await;
        assert!(cache.refill_blocked(&key).await.unwrap());
        let version = cache.version(&key).await.unwrap();
        assert!(cache.compare_and_swap(&key, &value, "row", &version).await.unwrap().is_none());
    }
}
