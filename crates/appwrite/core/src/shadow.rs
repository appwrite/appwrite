//! Shadow mode (`_APP_RUST_SHADOW=enabled`): the API answers copies of
//! production reads and changes nothing.
//!
//! A shadow process serves `GET` and `HEAD` only (anything else is a 405),
//! skips every write a read makes as a side effect (access times, key usage,
//! certificates, resource tokens, the response cache) and never schedules the
//! shutdown work (usage, audits, events, realtime, queues, deletes, abuse
//! resets, onboarding). Abuse limits are only read.
//!
//! Behind those skips, each layer refuses what got through and counts it:
//!
//! * every database is read-only at the SQL adapter
//!   (`Database::set_read_only`): it refuses any statement no read event
//!   labels before it runs, raw statements included, and reports each;
//! * [`WriteGuard`], on every database, counts and logs what it refuses: a
//!   statement of a write event, and any write that reached the adapter;
//! * [`ReadOnlyCache`], under every cache: loads, versioned entries included, so a read is
//!   served from PHP's cache as it would be live; a cache-aside fill after a miss is skipped
//!   without a lease (taking one writes it) and is not a refusal; a purge, flush or touch is;
//! * the queue publisher and the realtime and MQTT publishes refuse to send.
//!
//! Every refusal is logged (`rust_shadow_write_blocked`) and counted in
//! [`Shadow`]: in shadow mode a refusal is a bug in the skips above.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use async_trait::async_trait;
use php_std::types::Value as CacheValue;
use utopia_cache::telemetry::Telemetry;
use utopia_cache::{DynAdapter, Fields, Snapshot};
use utopia_database::change::Change;
use utopia_database::event::Event;
use utopia_database::hook::{Transform, Write, WriteContext};
use utopia_database::{Document, Kind};

/// What a refusal was about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    /// A database statement or write.
    Database,
    /// A cache save, purge or version.
    Cache,
    /// A queue job, or a realtime or MQTT publish.
    Publish,
}

impl Blocked {
    fn name(self) -> &'static str {
        match self {
            Blocked::Database => "database",
            Blocked::Cache => "cache",
            Blocked::Publish => "publish",
        }
    }
}

/// Shadow mode's refusal counters (`rust_shadow_write_blocked`, by kind).
#[derive(Debug, Default)]
pub struct Shadow {
    database: AtomicU64,
    cache: AtomicU64,
    publish: AtomicU64,
}

impl Shadow {
    /// `Some` when `_APP_RUST_SHADOW` is `enabled`.
    pub fn from_env() -> Option<Arc<Shadow>> {
        (utopia_system::env_or("_APP_RUST_SHADOW", "disabled") == "enabled").then(|| Arc::new(Shadow::default()))
    }

    /// Counts and logs a refused side effect; `what` names it.
    pub fn block(&self, kind: Blocked, what: &str) {
        let counter = match kind {
            Blocked::Database => &self.database,
            Blocked::Cache => &self.cache,
            Blocked::Publish => &self.publish,
        };
        let total = counter.fetch_add(1, Ordering::Relaxed) + 1;
        tracing::error!(
            metric = "rust_shadow_write_blocked",
            kind = kind.name(),
            what,
            total,
            "shadow mode refused a write"
        );
    }

    /// The refusals counted so far, of `kind`.
    pub fn blocked(&self, kind: Blocked) -> u64 {
        match kind {
            Blocked::Database => self.database.load(Ordering::Relaxed),
            Blocked::Cache => self.cache.load(Ordering::Relaxed),
            Blocked::Publish => self.publish.load(Ordering::Relaxed),
        }
    }

    /// The refusals counted so far, of every kind.
    pub fn blocked_total(&self) -> u64 {
        [Blocked::Database, Blocked::Cache, Blocked::Publish].into_iter().map(|k| self.blocked(k)).sum()
    }
}

/// Whether a shadow process serves `method`: `GET` and `HEAD` only.
pub fn serves(method: &str) -> bool {
    method == "GET" || method == "HEAD"
}

/// Refuses every write to a database: a transform refusing each statement
/// not run for a read, before it runs, and a write hook refusing whatever
/// write reached the adapter anyway.
pub struct WriteGuard {
    shadow: Arc<Shadow>,
}

impl WriteGuard {
    pub fn new(shadow: Arc<Shadow>) -> Self {
        Self { shadow }
    }

    /// What the read-only adapter calls for each statement it refuses that
    /// no hook saw (a raw statement, an event-less write): it is counted and
    /// logged as the hooks' refusals are.
    pub fn refused(&self) -> utopia_database::adapter::Refused {
        let shadow = self.shadow.clone();
        Arc::new(move |event: Option<Event>| {
            shadow.block(Blocked::Database, event.map_or("raw statement", Event::as_str));
        })
    }

    fn refuse(&self, what: &str) -> utopia_database::Error {
        self.shadow.block(Blocked::Database, what);
        utopia_database::Error::new(Kind::Database, format!("Shadow mode refused a database write ({what})."))
    }
}

impl Transform for WriteGuard {
    fn transform(&self, event: Event, query: String) -> utopia_database::Result<String> {
        if event.reads() { Ok(query) } else { Err(self.refuse(event.as_str())) }
    }
}

#[async_trait]
impl Write for WriteGuard {
    async fn after_document_create(
        &self,
        collection: &str,
        _: &[Document],
        _: &dyn WriteContext,
    ) -> utopia_database::Result<()> {
        Err(self.refuse(&format!("create {collection}")))
    }

    async fn after_document_update(
        &self,
        collection: &str,
        _: &str,
        _: &Document,
        _: &dyn WriteContext,
    ) -> utopia_database::Result<()> {
        Err(self.refuse(&format!("update {collection}")))
    }

    async fn after_document_batch_update(
        &self,
        collection: &str,
        _: &Document,
        _: &[Document],
        _: &dyn WriteContext,
    ) -> utopia_database::Result<()> {
        Err(self.refuse(&format!("update {collection}")))
    }

    async fn after_document_upsert(
        &self,
        collection: &str,
        _: &[Change],
        _: &dyn WriteContext,
    ) -> utopia_database::Result<()> {
        Err(self.refuse(&format!("upsert {collection}")))
    }

    async fn after_document_delete(
        &self,
        collection: &str,
        _: &[String],
        _: &dyn WriteContext,
    ) -> utopia_database::Result<()> {
        Err(self.refuse(&format!("delete {collection}")))
    }
}

/// A cache that only loads: saves, touches, purges and flushes are refused
/// (counted, and answered as not done). It keeps no versions: taking a
/// version writes one when the key has none (`LUA_VERSION`), so
/// `utopia-database` does not use its versioned document cache over it and
/// reads the database instead.
pub struct ReadOnlyCache {
    inner: Arc<dyn DynAdapter>,
    shadow: Arc<Shadow>,
}

impl ReadOnlyCache {
    pub fn new(inner: Arc<dyn DynAdapter>, shadow: Arc<Shadow>) -> Self {
        Self { inner, shadow }
    }

    fn refuse<T>(&self, what: &'static str, answer: T) -> std::future::Ready<utopia_cache::Result<T>> {
        self.shadow.block(Blocked::Cache, what);
        std::future::ready(Ok(answer))
    }

    /// A cache-aside fill: not written, and not a refusal.
    fn skip<T>(answer: T) -> std::future::Ready<utopia_cache::Result<T>> {
        std::future::ready(Ok(answer))
    }
}

impl utopia_cache::Adapter for ReadOnlyCache {
    async fn load(&self, key: &str, ttl: i64, hash: &str) -> utopia_cache::Result<Option<CacheValue>> {
        self.inner.dyn_load(key, ttl, hash).await
    }

    fn save(
        &self,
        _: &str,
        _: &CacheValue,
        _: &str,
        _: i64,
    ) -> impl Future<Output = utopia_cache::Result<bool>> + Send {
        Self::skip(false)
    }

    fn touch(&self, _: &str, _: &str) -> impl Future<Output = utopia_cache::Result<bool>> + Send {
        self.refuse("touch", false)
    }

    async fn list(&self, key: &str) -> utopia_cache::Result<Vec<String>> {
        self.inner.dyn_list(key).await
    }

    fn purge(&self, _: &str, _: &str) -> impl Future<Output = utopia_cache::Result<bool>> + Send {
        self.refuse("purge", false)
    }

    fn flush(&self) -> impl Future<Output = utopia_cache::Result<bool>> + Send {
        self.refuse("flush", false)
    }

    fn ping(&self) -> impl Future<Output = utopia_cache::Result<bool>> + Send {
        self.inner.dyn_ping()
    }

    fn size(&self) -> impl Future<Output = utopia_cache::Result<i64>> + Send {
        self.inner.dyn_size()
    }

    fn name(&self, key: Option<&str>) -> &str {
        self.inner.dyn_name(key)
    }

    fn batchable(&self) -> bool {
        self.inner.dyn_batchable()
    }

    async fn load_many(&self, key: &str, fields: &[&str], ttl: i64) -> utopia_cache::Result<Fields> {
        self.inner.dyn_load_many(key, fields, ttl).await
    }

    fn save_many(&self, _: &str, _: &Fields, _: i64) -> impl Future<Output = utopia_cache::Result<bool>> + Send {
        Self::skip(false)
    }

    fn supports_versioning(&self) -> bool {
        self.inner.dyn_supports_versioning()
    }

    fn version(&self, _: &str) -> impl Future<Output = utopia_cache::Result<String>> + Send {
        Self::skip(String::new())
    }

    fn load_versioned(&self, _: &str) -> impl Future<Output = utopia_cache::Result<Snapshot>> + Send {
        self.shadow.block(Blocked::Cache, "load_versioned");
        std::future::ready(Err(utopia_cache::Error::Unavailable {
            message: "Shadow mode keeps no cache versions".to_owned(),
            previous: None,
        }))
    }

    fn compare_and_swap(
        &self,
        _: &str,
        _: &CacheValue,
        _: &str,
        _: &str,
    ) -> impl Future<Output = utopia_cache::Result<Option<String>>> + Send {
        Self::skip(None)
    }

    async fn load_bytes(&self, key: &str, hash: &str) -> utopia_cache::Result<Option<Vec<u8>>> {
        self.inner.dyn_load_bytes(key, hash).await
    }

    fn save_bytes(
        &self,
        _: &str,
        _: &[u8],
        _: &str,
        _: i64,
    ) -> impl Future<Output = utopia_cache::Result<bool>> + Send {
        Self::skip(false)
    }

    fn compare_and_swap_bytes(
        &self,
        _: &str,
        _: &[u8],
        _: &str,
        _: &str,
    ) -> impl Future<Output = utopia_cache::Result<Option<String>>> + Send {
        Self::skip(None)
    }

    fn set_telemetry(&self, telemetry: Arc<dyn Telemetry>) {
        self.inner.dyn_set_telemetry(telemetry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use utopia_cache::{Cache, Memory};

    #[test]
    fn only_get_and_head_are_served() {
        assert!(serves("GET"));
        assert!(serves("HEAD"));
        for method in ["POST", "PUT", "PATCH", "DELETE", "OPTIONS"] {
            assert!(!serves(method), "{method}");
        }
    }

    #[test]
    fn statements_of_reads_pass_and_the_rest_are_refused() {
        let shadow = Arc::new(Shadow::default());
        let guard = WriteGuard::new(shadow.clone());
        assert_eq!(guard.transform(Event::DocumentFind, "SELECT 1".to_owned()).unwrap(), "SELECT 1");
        assert_eq!(shadow.blocked_total(), 0);
        for event in [Event::DocumentCreate, Event::DocumentUpdate, Event::DocumentsDelete, Event::CollectionCreate] {
            assert!(guard.transform(event, "INSERT".to_owned()).is_err());
        }
        assert_eq!(shadow.blocked(Blocked::Database), 4);
    }

    #[utopia_async::test]
    async fn the_cache_loads_and_refuses_writes() {
        let backing: Arc<dyn DynAdapter> = Arc::new(Memory::new());
        Cache::from_dyn(backing.clone()).save("k", &CacheValue::from("v"), "", 0).await.unwrap();
        let shadow = Arc::new(Shadow::default());
        let cache = Cache::from_dyn(Arc::new(ReadOnlyCache::new(backing.clone(), shadow.clone())));

        assert_eq!(cache.load("k", 60, "").await.unwrap(), Some(CacheValue::from("v")));
        assert!(!cache.save("k", &CacheValue::from("w"), "", 0).await.unwrap());
        assert!(!cache.save("other", &CacheValue::from("w"), "", 0).await.unwrap());
        assert_eq!(cache.supports_versioning(), Cache::from_dyn(backing.clone()).supports_versioning());
        assert_eq!(cache.lease("k").await.unwrap(), "");
        assert!(!cache.save_with_lease("k", &CacheValue::from("w"), "", "v1").await.unwrap());
        // Fills are skipped quietly; an invalidation is a refusal.
        assert_eq!(shadow.blocked(Blocked::Cache), 0);
        cache.purge("k", "").await.unwrap();

        let backing = Cache::from_dyn(backing);
        assert_eq!(backing.load("k", 60, "").await.unwrap(), Some(CacheValue::from("v")));
        assert_eq!(backing.load("other", 60, "").await.unwrap(), None);
        assert_eq!(shadow.blocked(Blocked::Cache), 1);
    }
}
