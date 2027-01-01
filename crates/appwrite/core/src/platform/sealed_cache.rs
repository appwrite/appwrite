//! `Appwrite\Encryption\SealedCache`: short-lived credentials kept in the shared cache encrypted
//! with the server key. PHP reads and writes the same entries.

use std::sync::Arc;

use php_std::Value;
use utopia_cache::{Adapter, Cache, Result};

use crate::crypto;

/// `SealedCache::PREFIX`.
const PREFIX: &str = "sealed:";

/// The value of a server key by its version.
type Key = fn(&str) -> Option<String>;

struct Sealed {
    cache: Arc<Cache>,
    /// The version values are encrypted with.
    version: String,
    key: Key,
}

/// `SealedCache::of()`: `cache`, with every value encrypted. An entry that does not decrypt is a miss.
pub fn of(cache: Arc<Cache>) -> Arc<Cache> {
    with_key(cache, crypto::key_version(), crypto::env_key)
}

fn with_key(cache: Arc<Cache>, version: String, key: Key) -> Arc<Cache> {
    Arc::new(Cache::from_dyn(Arc::new(Sealed { cache, version, key })))
}

fn key(key: &str) -> String {
    format!("{PREFIX}{key}")
}

impl Adapter for Sealed {
    async fn load(&self, name: &str, ttl: i64, hash: &str) -> Result<Option<Value>> {
        let stored = self.cache.load(&key(name), ttl, hash).await?;
        let Some(Value::Str(stored)) = stored else { return Ok(None) };
        let plain = std::str::from_utf8(stored.as_bytes()).ok().and_then(|stored| crypto::decrypt(stored, self.key));
        Ok(plain.map(|plain| Value::Str(plain.into())))
    }

    async fn save(&self, name: &str, data: &Value, hash: &str, ttl: i64) -> Result<bool> {
        // Without a key the value is not cached, rather than cached as it is.
        let Value::Str(plain) = data else { return Ok(false) };
        let Some(secret) = (self.key)(&self.version).filter(|key| !key.is_empty()) else { return Ok(false) };
        let sealed = crypto::encrypt(&secret, &self.version, plain.as_bytes());
        self.cache.save(&key(name), &Value::from(sealed.as_str()), hash, ttl).await
    }

    async fn touch(&self, name: &str, hash: &str) -> Result<bool> {
        self.cache.touch(&key(name), hash).await
    }

    async fn list(&self, name: &str) -> Result<Vec<String>> {
        self.cache.list(&key(name)).await
    }

    async fn purge(&self, name: &str, hash: &str) -> Result<bool> {
        self.cache.purge(&key(name), hash).await
    }

    /// The entries share a cache with everything else, so they cannot be flushed on their own.
    async fn flush(&self) -> Result<bool> {
        Ok(false)
    }

    async fn ping(&self) -> Result<bool> {
        self.cache.ping().await
    }

    async fn size(&self) -> Result<i64> {
        self.cache.size().await
    }

    fn name(&self, _key: Option<&str>) -> &str {
        "sealed"
    }
}

#[cfg(test)]
mod tests {
    use utopia_cache::Memory;

    use super::*;

    const VALUE: &str = r#"{"accessToken":"installation-token"}"#;

    /// Written by PHP's `OpenSSL::encrypt()`; `SealedCacheTest` reads the same fixture.
    const FIXTURE: &str = include_str!("../../../../../tests/resources/encryption/sealed-cache.json");

    fn shared() -> Arc<Cache> {
        Arc::new(Cache::from_dyn(Arc::new(Memory::new())))
    }

    fn sealed(cache: &Arc<Cache>) -> Arc<Cache> {
        with_key(cache.clone(), "1".into(), |version| (version == "1").then(|| "sealed-cache-test-key".into()))
    }

    #[utopia_async::test]
    async fn a_value_is_read_back_and_never_stored_as_it_is() {
        let shared = shared();
        let sealed = sealed(&shared);
        assert!(sealed.save("7", &VALUE.into(), "", 60).await.unwrap());

        assert_eq!(sealed.load("7", 60, "").await.unwrap(), Some(VALUE.into()));
        let Some(Value::Str(stored)) = shared.load("sealed:7", 60, "").await.unwrap() else { panic!("not stored") };
        assert!(!String::from_utf8_lossy(stored.as_bytes()).contains("installation-token"));
        // Entries written before values were encrypted are not read.
        shared.save("8", &VALUE.into(), "", 0).await.unwrap();
        assert_eq!(sealed.load("8", 60, "").await.unwrap(), None);
    }

    #[utopia_async::test]
    async fn a_value_that_does_not_decrypt_is_a_miss() {
        let shared = shared();
        for stored in ["", "text", "[]", VALUE] {
            shared.save("sealed:7", &stored.into(), "", 0).await.unwrap();
            assert_eq!(sealed(&shared).load("7", 60, "").await.unwrap(), None, "{stored}");
        }

        sealed(&shared).save("7", &VALUE.into(), "", 0).await.unwrap();
        let other = with_key(shared, "1".into(), |_| Some("another-key".into()));
        assert_eq!(other.load("7", 60, "").await.unwrap(), None);
    }

    #[utopia_async::test]
    async fn nothing_is_cached_without_a_key() {
        let shared = shared();
        let sealed = with_key(shared.clone(), "1".into(), |_| Some(String::new()));
        assert!(!sealed.save("7", &VALUE.into(), "", 60).await.unwrap());
        assert_eq!(shared.load("sealed:7", 60, "").await.unwrap(), None);
    }

    #[utopia_async::test]
    async fn an_entry_written_by_php_is_read() {
        let shared = shared();
        shared.save("sealed:7", &FIXTURE.trim().into(), "", 0).await.unwrap();
        assert_eq!(sealed(&shared).load("7", 60, "").await.unwrap(), Some(VALUE.into()));
    }
}
