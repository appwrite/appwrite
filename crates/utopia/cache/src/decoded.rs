//! Decoded payloads kept by their bytes: a payload read again (the same
//! project, user or collection definition on every request) is decoded
//! once, and later reads get the value decoded then.
//!
//! The same bytes always decode to the same value, so a kept value is
//! exactly what decoding again would give. Values are copy-on-write: a
//! caller changing its copy leaves the kept one as it was.

use std::sync::{LazyLock, Mutex, MutexGuard};

use bytes::Bytes;
use lru::LruCache;
use php_std::types::Value;

use crate::Result;

/// Payloads kept at most, in all.
pub(crate) const ENTRIES: usize = 1024;

/// Payload bytes kept at most, in all.
pub(crate) const BYTES: usize = 2 * 1024 * 1024;

/// Payloads longer than this are decoded every time.
pub(crate) const PAYLOAD: usize = 32 * 1024;

/// Locks of their own, so threads decoding different payloads seldom wait
/// for each other.
const SHARDS: usize = 16;

/// Payloads in one shard, least recently used first out, and their bytes.
struct Shard {
    values: LruCache<Bytes, Value, foldhash::fast::RandomState>,
    bytes: usize,
}

static KEPT: LazyLock<[Mutex<Shard>; SHARDS]> = LazyLock::new(|| {
    std::array::from_fn(|_| Mutex::new(Shard { values: LruCache::unbounded_with_hasher(Default::default()), bytes: 0 }))
});

fn shard(payload: &[u8]) -> MutexGuard<'static, Shard> {
    use std::hash::BuildHasher;
    static SPREAD: LazyLock<foldhash::fast::RandomState> = LazyLock::new(Default::default);
    let ends = (&payload[..payload.len().min(32)], &payload[payload.len().saturating_sub(32)..], payload.len());
    let index = (SPREAD.hash_one(ends) >> 32) as usize % SHARDS;
    KEPT[index].lock().unwrap_or_else(|e| e.into_inner())
}

/// What `decode` makes of `payload`: the value kept for the same bytes, or
/// `decode` of a copy of them, kept when it succeeds and the payload is at
/// most [`PAYLOAD`] bytes.
pub(crate) fn decoded(payload: &[u8], decode: impl FnOnce(&Bytes) -> Result<Value>) -> Result<Value> {
    if payload.len() > PAYLOAD {
        return decode(&Bytes::copy_from_slice(payload));
    }
    if let Some(value) = shard(payload).values.get(payload) {
        return Ok(value.clone());
    }
    let owned = Bytes::copy_from_slice(payload);
    let value = decode(&owned)?;
    keep(owned, value.clone());
    Ok(value)
}

fn keep(payload: Bytes, value: Value) {
    let mut shard = shard(&payload);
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
    KEPT.iter()
        .map(|s| s.lock().unwrap_or_else(|e| e.into_inner()))
        .fold((0, 0), |(n, b), s| (n + s.values.len(), b + s.bytes))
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

    /// Failures are not kept, and payloads past the cap are decoded each time.
    #[test]
    fn failures_and_large_payloads_are_not_kept() {
        let _serial = serial();
        assert!(decoded(b"not igbinary", unserialize).is_err());
        assert!(decoded(b"not igbinary", unserialize).is_err());
        let large = encoded(&document("large", PAYLOAD));
        assert!(large.len() > PAYLOAD);
        let mut calls = 0;
        for _ in 0..2 {
            decoded(&large, |b| {
                calls += 1;
                unserialize(b)
            })
            .unwrap();
        }
        assert_eq!(calls, 2);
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
}
