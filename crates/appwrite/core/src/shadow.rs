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
//!
//! # Dry runs of writes
//!
//! A write a shadow process is sent is still a 405, unless its route opted in
//! ([`crate::platform::Labels::dry_run`]) and the request says what the write PHP already
//! made started from ([`DryRun`]). Then the action runs as a dry run and nothing is written:
//!
//! * the project database is an [`Overlay`](utopia_database::adapter::overlay::Overlay) over
//!   the read-only one, seeded with the documents as they were before PHP's write (or absent,
//!   for those it created): writes go to its buffer and later reads see them;
//! * `ID::unique()` hands out the ids PHP generated, in order;
//! * the cache answers every load with a miss (PHP has purged and may have refilled what the
//!   request reads) and records purges instead of refusing them;
//! * queue jobs and realtime and MQTT publishes are recorded instead of refused;
//! * the shutdown work that publishes (deletes, events, audits, usage) runs before the
//!   response and is recorded; the rest of it (onboarding, the abuse reset, the session limit,
//!   an edition's shutdown hooks) is skipped and named in the effects.
//!
//! The guards above stay armed under all of it. The dry run is a task-local ([`dry_run`]): a
//! write made outside the request's future, or through a handle the dry run does not cover (the
//! platform database), still meets the read-only adapter, [`WriteGuard`] and the refusing
//! publisher, and is counted.

use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use php_std::types::Value as CacheValue;
use utopia_cache::telemetry::Telemetry;
use utopia_cache::{DynAdapter, Fields, Snapshot};
use utopia_database::adapter::overlay::Buffer;
use utopia_database::change::Change;
use utopia_database::event::Event;
use utopia_database::hook::{Transform, Write, WriteContext};
use utopia_database::{Document, Kind};
use utopia_http::Request;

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

/// Marks a request PHP copied to the shadow process.
pub const HEADER: &str = "x-appwrite-shadow";
/// The documents PHP's write changed, as they were before it: base64 of the JSON
/// `{"<collection>": {"<id>": <the document as the adapter stores it, or null when PHP created it>}}`.
pub const STATE_HEADER: &str = "x-appwrite-shadow-state";
/// The ids PHP's `ID::unique()` generated for the request, in order: a JSON list.
pub const IDS_HEADER: &str = "x-appwrite-shadow-ids";
/// `1`: answer with `{"status", "body", "effects"}` instead of the response alone.
pub const EFFECTS_HEADER: &str = "x-appwrite-shadow-effects";

/// Whether a shadow process may run `request` as a dry run, as far as the request says: a
/// write PHP copied, carrying the state it started from. The route decides the rest.
pub fn may_dry_run(request: &Request) -> bool {
    matches!(request.method(), "POST" | "PUT" | "PATCH" | "DELETE")
        && request.header(HEADER) == Some("1")
        && request.header(STATE_HEADER).is_some()
}

/// The dry run of one write request: what it reads instead of the stored documents, and what
/// it would have written, purged and published.
#[derive(Debug, Default)]
pub struct DryRun {
    buffer: Arc<Buffer>,
    ids: Vec<String>,
    wants_effects: bool,
    purged: Mutex<Vec<String>>,
    queued: Mutex<Vec<(String, serde_json::Value)>>,
    published: Mutex<Vec<(String, serde_json::Value)>>,
    skipped: Mutex<Vec<&'static str>>,
}

utopia_async::task_local! {
    static DRY_RUN: Arc<DryRun>;
}

/// The dry run the current future is part of ([`DryRun::scope`]), if any.
pub fn dry_run() -> Option<Arc<DryRun>> {
    DRY_RUN.try_with(Arc::clone).ok()
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl DryRun {
    /// The dry run `request` describes ([`STATE_HEADER`], [`IDS_HEADER`], [`EFFECTS_HEADER`]);
    /// `Err` says what is wrong with a header.
    pub fn of(request: &Request) -> Result<Arc<DryRun>, String> {
        Self::parse(
            request.header_or_empty(STATE_HEADER),
            request.header(IDS_HEADER),
            request.header(EFFECTS_HEADER) == Some("1"),
        )
    }

    /// [`DryRun::of`], from the headers' values.
    pub fn parse(state: &str, ids: Option<&str>, wants_effects: bool) -> Result<Arc<DryRun>, String> {
        use base64::Engine;
        let state = base64::engine::general_purpose::STANDARD
            .decode(state.trim())
            .map_err(|e| format!("{STATE_HEADER} is not base64: {e}"))?;
        let state: serde_json::Map<String, serde_json::Value> =
            serde_json::from_slice(&state).map_err(|e| format!("{STATE_HEADER} is not a JSON object: {e}"))?;
        let buffer = Buffer::new();
        for (collection, documents) in &state {
            let documents =
                documents.as_object().ok_or_else(|| format!("{STATE_HEADER}: {collection} is not an object"))?;
            for (id, document) in documents {
                let document = match document {
                    serde_json::Value::Null => None,
                    serde_json::Value::Object(fields) if !fields.is_empty() => {
                        match utopia_database::Value::from_json(document) {
                            utopia_database::Value::Array(attributes) => {
                                Some(Document::from_array_unchecked(attributes))
                            }
                            _ => return Err(format!("{STATE_HEADER}: {collection}/{id} is not a document")),
                        }
                    }
                    _ => return Err(format!("{STATE_HEADER}: {collection}/{id} is neither a document nor null")),
                };
                if document.as_ref().is_some_and(|d| d.id() != id) {
                    return Err(format!("{STATE_HEADER}: {collection}/{id} holds another document's $id"));
                }
                buffer.seed(collection, id, document);
            }
        }
        let ids = match ids {
            None => Vec::new(),
            Some(ids) => serde_json::from_str(ids).map_err(|e| format!("{IDS_HEADER} is not a JSON list: {e}"))?,
        };
        Ok(Arc::new(DryRun { buffer, ids, wants_effects, ..DryRun::default() }))
    }

    /// Runs `future` as this dry run: [`dry_run`] answers it there, and `ID::unique()` hands
    /// out PHP's ids first.
    pub async fn scope<F: Future>(self: &Arc<Self>, future: F) -> F::Output {
        DRY_RUN.scope(self.clone(), utopia_database::id::scripted(self.ids.clone(), future)).await
    }

    /// What the project database's overlays write to.
    pub fn buffer(&self) -> Arc<Buffer> {
        self.buffer.clone()
    }

    /// Whether the caller asked for the effects ([`EFFECTS_HEADER`]).
    pub fn wants_effects(&self) -> bool {
        self.wants_effects
    }

    /// Records a cache purge: the key as the cache's adapter is given it (namespace included),
    /// then the hash field when one alone is purged.
    pub fn purged(&self, key: &str, hash: &str) {
        locked(&self.purged).push(if hash.is_empty() { key.to_owned() } else { format!("{key} {hash}") });
    }

    /// Records a queue job.
    pub fn queued(&self, queue: &str, payload: serde_json::Value) {
        locked(&self.queued).push((queue.to_owned(), payload));
    }

    /// Records a realtime or MQTT publish; a message that is not JSON is recorded as text.
    pub fn published(&self, channel: &str, message: &[u8]) {
        let message = serde_json::from_slice(message)
            .unwrap_or_else(|_| serde_json::Value::String(String::from_utf8_lossy(message).into_owned()));
        locked(&self.published).push((channel.to_owned(), message));
    }

    /// Records a side effect the dry run neither made nor recorded.
    pub fn skipped(&self, what: &'static str) {
        locked(&self.skipped).push(what);
    }

    /// What the request would have done: `database` (the document writes, in order, each
    /// document as the adapter would store it), `cache` (the purged keys), `queues` (the jobs),
    /// `pubsub` (the realtime and MQTT publishes) and `skipped`.
    pub fn effects(&self) -> serde_json::Value {
        let database: Vec<serde_json::Value> = self
            .buffer
            .writes()
            .into_iter()
            .map(|write| {
                let document = write.document.map(|document| {
                    utopia_database::value::to_plain(&utopia_database::Value::from(document)).to_json()
                });
                serde_json::json!({
                    "op": write.op.as_str(),
                    "collection": write.collection,
                    "id": write.id,
                    "document": document,
                })
            })
            .collect();
        let pairs = |entries: &Mutex<Vec<(String, serde_json::Value)>>, name: &str, value: &str| {
            locked(entries).iter().map(|(n, v)| serde_json::json!({ name: n, value: v })).collect::<Vec<_>>()
        };
        serde_json::json!({
            "database": database,
            "cache": *locked(&self.purged),
            "queues": pairs(&self.queued, "queue", "payload"),
            "pubsub": pairs(&self.published, "channel", "message"),
            "skipped": *locked(&self.skipped),
        })
    }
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
/// (counted, and answered as not done). In a dry run ([`dry_run`]) every load is a miss, since
/// PHP has purged what the request writes and may have filled it again, and a purge is
/// recorded instead of refused. It keeps no versions: taking a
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
        if dry_run().is_some() {
            return Ok(None);
        }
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

    fn purge(&self, key: &str, hash: &str) -> impl Future<Output = utopia_cache::Result<bool>> + Send {
        match dry_run() {
            Some(run) => {
                run.purged(key, hash);
                std::future::ready(Ok(true))
            }
            None => self.refuse("purge", false),
        }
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
        if dry_run().is_some() {
            return Ok(Fields::default());
        }
        self.inner.dyn_load_many(key, fields, ttl).await
    }

    fn save_many(&self, _: &str, _: &Fields, _: i64) -> impl Future<Output = utopia_cache::Result<bool>> + Send {
        Self::skip(false)
    }

    /// Not in a dry run: a write behind the versioned cache's fence registers itself there
    /// first (a cache write), which a dry run cannot do. Its writes purge without the fence.
    fn supports_versioning(&self) -> bool {
        dry_run().is_none() && self.inner.dyn_supports_versioning()
    }

    fn version(&self, _: &str) -> impl Future<Output = utopia_cache::Result<String>> + Send {
        Self::skip(String::new())
    }

    async fn load_versioned(&self, key: &str) -> utopia_cache::Result<Snapshot> {
        let snapshot = if dry_run().is_some() { None } else { self.inner.dyn_peek_versioned(key).await? };
        snapshot.ok_or_else(|| utopia_cache::Error::Unavailable {
            message: "Shadow mode creates no cache versions".to_owned(),
            previous: None,
        })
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
        if dry_run().is_some() {
            return Ok(None);
        }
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
    fn state(json: &serde_json::Value) -> String {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode(json.to_string())
    }

    #[test]
    fn a_dry_run_reads_its_state_and_refuses_one_that_is_not_documents() {
        let run = DryRun::parse(
            &state(&serde_json::json!({ "users": { "u1": { "$id": "u1", "name": "Ada" }, "u2": null } })),
            Some(r#"["a", "b"]"#),
            true,
        )
        .unwrap();
        assert!(run.wants_effects());
        assert_eq!(run.ids, ["a", "b"]);
        assert_eq!(run.effects()["database"], serde_json::json!([]), "the state is not a write");

        for bad in [
            "not base64!".to_owned(),
            state(&serde_json::json!([])),
            state(&serde_json::json!({ "users": [] })),
            state(&serde_json::json!({ "users": { "u1": "Ada" } })),
            state(&serde_json::json!({ "users": { "u1": {} } })),
            state(&serde_json::json!({ "users": { "u1": { "$id": "u2" } } })),
        ] {
            assert!(DryRun::parse(&bad, None, false).is_err(), "{bad}");
        }
        assert!(DryRun::parse(&state(&serde_json::json!({})), Some("{}"), false).is_err());
    }

    /// Inside a dry run the cache misses and records purges; outside it, and in a task the dry
    /// run spawned, a purge is refused and counted as before.
    #[utopia_async::test]
    async fn a_dry_run_s_cache_misses_and_records_purges_and_a_task_outside_it_is_refused() {
        let backing: Arc<dyn DynAdapter> = Arc::new(Memory::new());
        Cache::from_dyn(backing.clone()).save("k", &CacheValue::from("v"), "", 0).await.unwrap();
        let shadow = Arc::new(Shadow::default());
        let cache = Arc::new(Cache::from_dyn(Arc::new(ReadOnlyCache::new(backing.clone(), shadow.clone()))));
        let run = DryRun::parse(&state(&serde_json::json!({})), None, true).unwrap();

        let spawned = run
            .scope(async {
                assert_eq!(cache.load("k", 60, "").await.unwrap(), None, "a dry run read PHP's cache");
                assert!(!cache.supports_versioning());
                assert!(cache.purge("k", "").await.unwrap());
                assert!(cache.purge("k", "field").await.unwrap());
                assert!(!cache.save("k", &CacheValue::from("w"), "", 0).await.unwrap());
                let cache = cache.clone();
                // A task the dry run spawns is not part of it, even awaited inside it.
                utopia_async::spawn(async move { cache.purge("spawned", "").await }).await
            })
            .await;
        assert!(!spawned.unwrap().unwrap(), "a task outside the dry run purged");
        assert_eq!(shadow.blocked(Blocked::Cache), 1);
        assert_eq!(run.effects()["cache"], serde_json::json!(["k", "k field"]));

        assert!(!cache.purge("k", "").await.unwrap());
        assert_eq!(shadow.blocked(Blocked::Cache), 2);
        assert_eq!(cache.load("k", 60, "").await.unwrap(), Some(CacheValue::from("v")), "the entry was purged");
        assert_eq!(run.effects()["cache"], serde_json::json!(["k", "k field"]));
    }
}
