//! Decoded payloads kept by their bytes: a payload read again (the same
//! project, user or collection definition on every request) is decoded
//! once, and later reads get the value decoded then.
//!
//! The same bytes always decode to the same value, so a kept value is
//! exactly what decoding again would give. Values are copy-on-write: a
//! caller changing its copy leaves the kept one as it was.
//!
//! Payloads up to [`PAYLOAD`] bytes share one budget. Larger ones, up to
//! [`LARGE_PAYLOAD`] (a user with a thousand sessions, read on each of its
//! requests), have a few places of their own, found by their length and
//! then compared byte for byte, so they neither push the small ones out nor
//! cost a hash of their bytes.
//!
//! With telemetry ([`count_with`]), each payload is counted on `cache.decoded` by `outcome`:
//! `hit` (a kept value), `miss` (decoded now) or `uncached` (longer than [`LARGE_PAYLOAD`]).
//! A miss is a cold read, decoded and then built into a document anew. The counter is
//! temporary: it tells whether cold reads are common enough to need a cheaper format of
//! their own (Serialization stage 2, option B).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock};

use bytes::Bytes;
use lru::LruCache;
use php_std::types::Value;
use utopia_telemetry::{Counter, Telemetry, Value as Attribute};

use crate::Result;

/// Payloads kept at most, in all.
pub(crate) const ENTRIES: usize = 1024;

/// Payload bytes kept at most, in all.
pub(crate) const BYTES: usize = 2 * 1024 * 1024;

/// Payloads longer than this are kept among the large ones.
pub(crate) const PAYLOAD: usize = 32 * 1024;

/// Large payloads kept at most.
pub(crate) const LARGE_ENTRIES: usize = 4;

/// Large payload bytes kept at most. A decoded document takes about 15
/// times its payload's bytes (and the database's document built from it as
/// much again), so this keeps them to some 32 MiB.
pub(crate) const LARGE_BYTES: usize = 1024 * 1024;

/// Payloads longer than this are decoded every time.
pub(crate) const LARGE_PAYLOAD: usize = 1024 * 1024;

/// Locks of their own, so threads decoding different payloads seldom wait
/// for each other.
const SHARDS: usize = 16;

/// Payloads in one shard, least recently used first out, and their bytes.
struct Shard {
    values: LruCache<Bytes, Value, foldhash::fast::RandomState>,
    bytes: usize,
}

static ENABLED: AtomicBool = AtomicBool::new(true);

static KEPT: OnceLock<[Mutex<Shard>; SHARDS]> = OnceLock::new();

fn kept_shards() -> &'static [Mutex<Shard>; SHARDS] {
    KEPT.get_or_init(|| {
        std::array::from_fn(|_| {
            Mutex::new(Shard { values: LruCache::unbounded_with_hasher(Default::default()), bytes: 0 })
        })
    })
}

fn shard(payload: &[u8]) -> MutexGuard<'static, Shard> {
    use std::hash::BuildHasher;
    static SPREAD: LazyLock<foldhash::fast::RandomState> = LazyLock::new(Default::default);
    let ends = (&payload[..payload.len().min(32)], &payload[payload.len().saturating_sub(32)..], payload.len());
    let index = (SPREAD.hash_one(ends) >> 32) as usize % SHARDS;
    kept_shards()[index].lock().unwrap_or_else(|e| e.into_inner())
}

/// Enables or disables the process-wide in-memory cache of decoded payloads.
///
/// Enabled by default for high-QPS servers that decode the same hot payloads
/// repeatedly. Low-frequency background tasks and schedulers can pass `false`
/// at startup to avoid retaining up to tens of megabytes of decoded payloads
/// between ticks while still reading and writing the underlying cache backend.
/// Passing `false` also drops any payloads already kept.
pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Release);
    if !enabled {
        if let Some(shards) = KEPT.get() {
            for shard in shards {
                let mut shard = shard.lock().unwrap_or_else(|e| e.into_inner());
                shard.values.clear();
                shard.bytes = 0;
            }
        }
        large().clear();
    }
}

/// The large payloads kept, most recently used last.
static LARGE: Mutex<Vec<(Bytes, Value)>> = Mutex::new(Vec::new());

fn large() -> MutexGuard<'static, Vec<(Bytes, Value)>> {
    LARGE.lock().unwrap_or_else(|e| e.into_inner())
}

/// `cache.decoded`, once telemetry is given.
static DECODED: OnceLock<Counter> = OnceLock::new();

/// Counts each payload on `cache.decoded` from now on. The first telemetry given wins.
pub(crate) fn count_with(telemetry: &Arc<dyn Telemetry>) {
    let _ = DECODED.get_or_init(|| {
        telemetry.counter(
            "cache.decoded",
            Some("{payload}"),
            Some("Cache payloads read, by whether they were kept decoded."),
        )
    });
}

fn count(outcome: &'static str) {
    if let Some(decoded) = DECODED.get() {
        decoded.add(1, &[("outcome", Attribute::from(outcome))]);
    }
}

/// What `decode` makes of `payload`: the value kept for the same bytes, or
/// `decode` of a copy of them, kept when it succeeds and the payload is at
/// most [`LARGE_PAYLOAD`] bytes.
pub(crate) fn decoded(payload: &[u8], decode: impl FnOnce(&Bytes) -> Result<Value>) -> Result<Value> {
    if !ENABLED.load(Ordering::Acquire) || payload.len() > LARGE_PAYLOAD {
        count("uncached");
        return decode(&Bytes::copy_from_slice(payload));
    }
    if payload.len() > PAYLOAD {
        return decoded_large(payload, decode);
    }
    if let Some(value) = shard(payload).values.get(payload) {
        count("hit");
        return Ok(value.clone());
    }
    count("miss");
    let owned = Bytes::copy_from_slice(payload);
    let value = decode(&owned)?;
    keep(owned, value.clone());
    Ok(value)
}

/// [`decoded`] of a payload longer than [`PAYLOAD`]. The bytes of a kept
/// payload of the same length are compared outside the lock.
fn decoded_large(payload: &[u8], decode: impl FnOnce(&Bytes) -> Result<Value>) -> Result<Value> {
    let candidates: Vec<(Bytes, Value)> =
        large().iter().filter(|(bytes, _)| bytes.len() == payload.len()).cloned().collect();
    if let Some((bytes, value)) = candidates.into_iter().find(|(bytes, _)| bytes[..] == *payload) {
        let mut kept = large();
        if let Some(at) = kept.iter().position(|(b, _)| b.as_ptr() == bytes.as_ptr()) {
            let entry = kept.remove(at);
            kept.push(entry);
        }
        count("hit");
        return Ok(value);
    }
    count("miss");
    let owned = Bytes::copy_from_slice(payload);
    let value = decode(&owned)?;
    let mut kept = large();
    if !ENABLED.load(Ordering::Acquire) {
        return Ok(value);
    }
    if !kept.iter().any(|(b, _)| b[..] == owned[..]) {
        kept.push((owned, value.clone()));
    }
    while kept.len() > LARGE_ENTRIES || kept.iter().map(|(b, _)| b.len()).sum::<usize>() > LARGE_BYTES {
        kept.remove(0);
    }
    Ok(value)
}

fn keep(payload: Bytes, value: Value) {
    if !ENABLED.load(Ordering::Acquire) {
        return;
    }
    let mut shard = shard(&payload);
    if !ENABLED.load(Ordering::Acquire) {
        return;
    }
    let size = payload.len();
    if let Some(previous) = shard.values.put(payload, value) {
        drop(previous);
        return;
    }
    shard.bytes += size;
    let (entries, bytes) = (ENTRIES / SHARDS, BYTES / SHARDS);
    while shard.values.len() > entries || shard.bytes > bytes {
        match shard.values.pop_lru() {
            Some((evicted, _)) => shard.bytes -= evicted.len(),
            None => break,
        }
    }
}

/// How many payloads and bytes are kept.
#[cfg(test)]
pub(crate) fn kept() -> (usize, usize) {
    let Some(shards) = KEPT.get() else {
        return (0, 0);
    };
    shards
        .iter()
        .map(|s| s.lock().unwrap_or_else(|e| e.into_inner()))
        .fold((0, 0), |(n, b), s| (n + s.values.len(), b + s.bytes))
}

/// How many large payloads and bytes are kept.
#[cfg(test)]
pub(crate) fn kept_large() -> (usize, usize) {
    let kept = large();
    (kept.len(), kept.iter().map(|(b, _)| b.len()).sum())
}

#[cfg(test)]
mod tests {
    use php_std::types::{Array, ArrayKey};

    use super::*;

    /// The tests share the kept payloads; one at a time keeps the bounds
    /// test from evicting another test's payload.
    static SERIAL: Mutex<()> = Mutex::new(());

    fn serial() -> MutexGuard<'static, ()> {
        SERIAL.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn encoded(value: &Value) -> Vec<u8> {
        php_std::igbinary::serialize(value)
    }

    fn unserialize(bytes: &Bytes) -> Result<Value> {
        php_std::igbinary::unserialize(bytes).map_err(|e| crate::Error::Runtime(e.to_string()))
    }

    fn document(id: &str, padding: usize) -> Value {
        let mut a = Array::new();
        a.set(ArrayKey::from("$id"), Value::from(id));
        a.set(ArrayKey::from("name"), Value::from("x".repeat(padding).as_str()));
        Value::Array(a)
    }

    /// The same bytes decode once; a changed payload decodes anew.
    #[test]
    fn the_same_bytes_decode_once() {
        let _serial = serial();
        let payload = encoded(&document("decodes-once", 3));
        let mut calls = 0;
        for _ in 0..3 {
            let value = decoded(&payload, |b| {
                calls += 1;
                unserialize(b)
            })
            .unwrap();
            assert_eq!(value, document("decodes-once", 3));
        }
        assert_eq!(calls, 1);
        let other = encoded(&document("decodes-once", 4));
        assert_eq!(decoded(&other, unserialize).unwrap(), document("decodes-once", 4));
    }

    /// A caller changing its copy leaves the kept value as it was.
    #[test]
    fn a_changed_copy_leaves_the_kept_value() {
        let _serial = serial();
        let payload = encoded(&document("copy-on-write", 3));
        let Value::Array(mut first) = decoded(&payload, unserialize).unwrap() else { panic!("an array") };
        first.set(ArrayKey::from("name"), Value::from("changed"));
        first.remove(&ArrayKey::from("$id"));
        let again = decoded(&payload, |_| panic!("kept")).unwrap();
        assert_eq!(again, document("copy-on-write", 3));
    }

    /// Failures are not kept, and payloads past the large cap are decoded each time.
    #[test]
    fn failures_and_oversized_payloads_are_not_kept() {
        let _serial = serial();
        assert!(decoded(b"not igbinary", unserialize).is_err());
        assert!(decoded(b"not igbinary", unserialize).is_err());
        let oversized = encoded(&document("oversized", LARGE_PAYLOAD));
        assert!(oversized.len() > LARGE_PAYLOAD);
        let mut calls = 0;
        for _ in 0..2 {
            decoded(&oversized, |b| {
                calls += 1;
                unserialize(b)
            })
            .unwrap();
        }
        assert_eq!(calls, 2);
    }

    /// A large payload decodes once, a large payload of the same length but
    /// other bytes decodes anew, and the large ones stay within their bounds.
    #[test]
    fn large_payloads_decode_once_within_bounds() {
        let _serial = serial();
        let payload = encoded(&document("large-a", PAYLOAD));
        assert!(payload.len() > PAYLOAD);
        let mut calls = 0;
        for _ in 0..3 {
            let value = decoded(&payload, |b| {
                calls += 1;
                unserialize(b)
            })
            .unwrap();
            assert_eq!(value, document("large-a", PAYLOAD));
        }
        assert_eq!(calls, 1);
        let same_length = encoded(&document("large-b", PAYLOAD));
        assert_eq!(same_length.len(), payload.len());
        assert_eq!(decoded(&same_length, unserialize).unwrap(), document("large-b", PAYLOAD));
        decoded(&payload, |_| panic!("still kept")).unwrap();

        for i in 0..(LARGE_ENTRIES + 3) {
            decoded(&encoded(&document(&format!("large-bounded-{i}"), PAYLOAD + i)), unserialize).unwrap();
        }
        let (entries, bytes) = kept_large();
        assert!(entries <= LARGE_ENTRIES, "{entries} large payloads kept");
        assert!(bytes <= LARGE_BYTES, "{bytes} large bytes kept");
        let recent = encoded(&document(&format!("large-bounded-{}", LARGE_ENTRIES + 2), PAYLOAD + LARGE_ENTRIES + 2));
        decoded(&recent, |_| panic!("the most recent large payload is kept")).unwrap();
        let mut decodes = 0;
        decoded(&payload, |b| {
            decodes += 1;
            unserialize(b)
        })
        .unwrap();
        assert_eq!(decodes, 1, "the least recently used large payload went first");
        for i in 0..5 {
            decoded(&encoded(&document(&format!("large-budget-{i}"), LARGE_BYTES / 5)), unserialize).unwrap();
        }
        assert!(kept_large().1 <= LARGE_BYTES);
    }

    /// Past the entry count or the byte budget, the least recently used go.
    #[test]
    fn kept_payloads_stay_within_bounds() {
        let _serial = serial();
        for i in 0..(ENTRIES + 500) {
            decoded(&encoded(&document(&format!("bounded-{i}"), 2000)), unserialize).unwrap();
        }
        let (entries, bytes) = kept();
        assert!(entries <= ENTRIES, "{entries} payloads kept");
        assert!(bytes <= BYTES, "{bytes} bytes kept");
        let recent = encoded(&document(&format!("bounded-{}", ENTRIES + 499), 2000));
        decoded(&recent, |_| panic!("the most recent payload is kept")).unwrap();
    }

    /// Disabling the decoded cache clears any retained small and large
    /// payloads, skips retaining subsequent reads, and yields unshared values.
    #[test]
    fn disabling_clears_and_skips_in_memory_cache() {
        struct Reenable;
        impl Drop for Reenable {
            fn drop(&mut self) {
                set_enabled(true);
            }
        }

        let _serial = serial();
        let _guard = Reenable;

        let small = encoded(&document("disable-small", 3));
        let large_payload = encoded(&document("disable-large", PAYLOAD));
        decoded(&small, unserialize).unwrap();
        decoded(&large_payload, unserialize).unwrap();
        assert!(kept().0 > 0);
        assert!(kept_large().0 > 0);

        set_enabled(false);
        assert_eq!(kept(), (0, 0));
        assert_eq!(kept_large(), (0, 0));

        let mut small_calls = 0;
        let mut large_calls = 0;
        for _ in 0..3 {
            let value = decoded(&small, |b| {
                small_calls += 1;
                unserialize(b)
            })
            .unwrap();
            let Value::Array(arr) = value else { panic!("an array") };
            assert!(!arr.is_shared());

            let value = decoded(&large_payload, |b| {
                large_calls += 1;
                unserialize(b)
            })
            .unwrap();
            let Value::Array(arr) = value else { panic!("an array") };
            assert!(!arr.is_shared());
        }
        assert_eq!(small_calls, 3);
        assert_eq!(large_calls, 3);
        assert_eq!(kept(), (0, 0));
        assert_eq!(kept_large(), (0, 0));

        set_enabled(true);
        let mut reenabled_calls = 0;
        for _ in 0..2 {
            decoded(&small, |b| {
                reenabled_calls += 1;
                unserialize(b)
            })
            .unwrap();
        }
        assert_eq!(reenabled_calls, 1);

        // An in-flight decode that finishes after `set_enabled(false)` must not repopulate the cache.
        let in_flight_small = encoded(&document("in-flight-small", 3));
        let in_flight_large = encoded(&document("in-flight-large", PAYLOAD));
        decoded(&in_flight_small, |b| {
            set_enabled(false);
            unserialize(b)
        })
        .unwrap();
        assert_eq!(kept(), (0, 0));

        set_enabled(true);
        decoded(&in_flight_large, |b| {
            set_enabled(false);
            unserialize(b)
        })
        .unwrap();
        assert_eq!(kept_large(), (0, 0));
    }
}
