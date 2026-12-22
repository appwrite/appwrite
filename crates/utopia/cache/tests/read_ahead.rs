//! Loads started ahead ([`ReadAhead`], `Cache::read_ahead`): each served once to a load of the
//! same key, field and time to live in the scope, never past a write to the key, and nothing
//! outside a scope.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_std::types::Value;
use utopia_cache::{Adapter, Cache, DynAdapter, Memory, ReadAhead};

/// A memory cache that counts the loads that reach it.
#[derive(Default)]
struct Counted {
    inner: Memory,
    loads: AtomicUsize,
    versions: AtomicUsize,
}

impl Adapter for Counted {
    async fn load(&self, key: &str, ttl: i64, hash: &str) -> utopia_cache::Result<Option<Value>> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        self.inner.load(key, ttl, hash).await
    }
    async fn save(&self, key: &str, data: &Value, hash: &str, ttl: i64) -> utopia_cache::Result<bool> {
        self.inner.save(key, data, hash, ttl).await
    }
    async fn touch(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        self.inner.touch(key, hash).await
    }
    async fn list(&self, key: &str) -> utopia_cache::Result<Vec<String>> {
        self.inner.list(key).await
    }
    async fn purge(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        self.inner.purge(key, hash).await
    }
    async fn flush(&self) -> utopia_cache::Result<bool> {
        self.inner.flush().await
    }
    async fn ping(&self) -> utopia_cache::Result<bool> {
        self.inner.ping().await
    }
    async fn size(&self) -> utopia_cache::Result<i64> {
        self.inner.size().await
    }
    fn name(&self, key: Option<&str>) -> &str {
        self.inner.name(key)
    }
    fn supports_versioning(&self) -> bool {
        true
    }
    async fn version(&self, key: &str) -> utopia_cache::Result<String> {
        self.versions.fetch_add(1, Ordering::SeqCst);
        self.inner.version(key).await
    }
}

fn cache() -> (Arc<Counted>, Cache) {
    let adapter = Arc::new(Counted::default());
    let cache = Cache::from_dyn(adapter.clone() as Arc<dyn DynAdapter>);
    (adapter, cache)
}

#[utopia_async::test]
async fn a_load_started_ahead_serves_one_load() {
    let (adapter, cache) = cache();
    cache.save("Docs:1", &Value::from("Ada"), "f", 0).await.unwrap();
    ReadAhead::scope(async {
        cache.read_ahead("docs:1", 60, "F");
        assert_eq!(cache.load("Docs:1", 60, "f").await.unwrap(), Some(Value::from("Ada")));
        assert_eq!(adapter.loads.load(Ordering::SeqCst), 1);
        // Served once: the next load reads again.
        assert_eq!(cache.load("Docs:1", 60, "f").await.unwrap(), Some(Value::from("Ada")));
        assert_eq!(adapter.loads.load(Ordering::SeqCst), 2);
        // A slot read ahead twice serves two loads, whatever the key's case.
        cache.read_ahead("docs:1", 60, "f");
        cache.read_ahead("DOCS:1", 60, "f");
        assert_eq!(cache.load("docs:1", 60, "f").await.unwrap(), Some(Value::from("Ada")));
        assert_eq!(cache.load("docs:1", 60, "f").await.unwrap(), Some(Value::from("Ada")));
        assert_eq!(adapter.loads.load(Ordering::SeqCst), 4);
    })
    .await;
}

#[utopia_async::test]
async fn a_write_to_the_key_drops_its_loads() {
    let (adapter, cache) = cache();
    cache.save("docs:1", &Value::from("Ada"), "f", 0).await.unwrap();
    cache.save("docs:2", &Value::from("Bob"), "f", 0).await.unwrap();
    ReadAhead::scope(async {
        cache.read_ahead("docs:1", 60, "f");
        cache.read_ahead("docs:2", 60, "f");
        utopia_async::sleep(std::time::Duration::from_millis(20)).await;
        cache.save("docs:1", &Value::from("Eve"), "f", 0).await.unwrap();
        assert_eq!(cache.load("docs:1", 60, "f").await.unwrap(), Some(Value::from("Eve")));
        // Another key's load stays.
        assert_eq!(cache.load("docs:2", 60, "f").await.unwrap(), Some(Value::from("Bob")));
        assert_eq!(adapter.loads.load(Ordering::SeqCst), 3);
        cache.read_ahead("docs:2", 60, "f");
        cache.purge("docs:2", "").await.unwrap();
        assert_eq!(cache.load("docs:2", 60, "f").await.unwrap(), None);
    })
    .await;
}

#[utopia_async::test]
async fn only_the_same_field_and_ttl_are_served() {
    let (adapter, cache) = cache();
    cache.save("docs:1", &Value::from("Ada"), "f", 0).await.unwrap();
    ReadAhead::scope(async {
        cache.read_ahead("docs:1", 60, "f");
        // The scope's task runs the load once the work waits.
        utopia_async::sleep(std::time::Duration::from_millis(5)).await;
        assert_eq!(adapter.loads.load(Ordering::SeqCst), 1);
        assert_eq!(cache.load("docs:1", 30, "f").await.unwrap(), Some(Value::from("Ada")));
        cache.load("docs:1", 60, "g").await.unwrap();
        assert_eq!(adapter.loads.load(Ordering::SeqCst), 3);
        // A cache over another adapter has loads of its own.
        let (other, other_cache) = self::cache();
        assert_eq!(other_cache.load("docs:1", 60, "f").await.unwrap(), None);
        assert_eq!(other.loads.load(Ordering::SeqCst), 1);
    })
    .await;
}

#[utopia_async::test]
async fn a_version_read_ahead_serves_one_lease() {
    let (adapter, cache) = cache();
    let version = cache.lease("docs:1").await.unwrap();
    ReadAhead::scope(async {
        cache.read_ahead_lease("DOCS:1");
        assert_eq!(cache.lease("docs:1").await.unwrap(), version);
        assert_eq!(adapter.versions.load(Ordering::SeqCst), 2);
        // Served once: the next lease reads again.
        assert_eq!(cache.lease("docs:1").await.unwrap(), version);
        assert_eq!(adapter.versions.load(Ordering::SeqCst), 3);
        // Another key's version is not served.
        cache.read_ahead_lease("docs:1");
        utopia_async::sleep(std::time::Duration::from_millis(5)).await;
        assert_ne!(cache.lease("docs:2").await.unwrap(), version);
        assert_eq!(adapter.versions.load(Ordering::SeqCst), 5);
    })
    .await;
}

#[utopia_async::test]
async fn a_write_to_the_key_drops_its_version() {
    let (_, cache) = cache();
    let version = cache.lease("docs:1").await.unwrap();
    ReadAhead::scope(async {
        cache.read_ahead_lease("docs:1");
        utopia_async::sleep(std::time::Duration::from_millis(20)).await;
        cache.save("docs:1", &Value::from("Ada"), "f", 0).await.unwrap();
        assert_ne!(cache.lease("docs:1").await.unwrap(), version);
        let saved = cache.lease("docs:1").await.unwrap();
        cache.read_ahead_lease("docs:1");
        utopia_async::sleep(std::time::Duration::from_millis(20)).await;
        cache.flush().await.unwrap();
        assert_ne!(cache.lease("docs:1").await.unwrap(), saved);
    })
    .await;
}

#[utopia_async::test]
async fn nothing_is_read_ahead_outside_a_scope() {
    let (adapter, cache) = cache();
    assert!(!ReadAhead::active());
    cache.read_ahead("docs:1", 60, "f");
    cache.read_ahead_lease("docs:1");
    utopia_async::sleep(std::time::Duration::from_millis(20)).await;
    assert_eq!(adapter.loads.load(Ordering::SeqCst), 0);
    assert_eq!(adapter.versions.load(Ordering::SeqCst), 0);
    assert_eq!(cache.load("docs:1", 60, "f").await.unwrap(), None);
    assert_eq!(adapter.loads.load(Ordering::SeqCst), 1);
}
