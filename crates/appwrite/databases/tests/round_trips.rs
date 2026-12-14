//! The cache round trips a document read and a list make once the process knows the project,
//! the database and the collection: every load starts while the project's generation is
//! checked (`Labels::read_ahead`), so the request waits on one round trip, as many loads as
//! before.

mod support;

use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use php_std::types::Value as CacheValue;
use support::{ADA, key, remove_databases, stack_with_cache};
use utopia_cache::{Adapter, Memory};

/// A memory cache that answers each operation after a network round trip, counting the
/// operations and the rounds of them made one after another.
#[derive(Default)]
struct Trips {
    inner: Memory,
    operations: Mutex<Vec<String>>,
    in_flight: AtomicUsize,
    rounds: AtomicUsize,
}

impl Trips {
    async fn trip(&self, what: String) {
        self.operations.lock().unwrap().push(what);
        if self.in_flight.fetch_add(1, SeqCst) == 0 {
            self.rounds.fetch_add(1, SeqCst);
        }
        let _ = utopia_async::spawn_blocking(|| std::thread::sleep(Duration::from_micros(400))).await;
        self.in_flight.fetch_sub(1, SeqCst);
    }

    /// The operations and rounds since the last call.
    fn take(&self) -> (Vec<String>, usize) {
        (std::mem::take(&mut *self.operations.lock().unwrap()), self.rounds.swap(0, SeqCst))
    }
}

impl Adapter for Trips {
    async fn load(&self, key: &str, ttl: i64, hash: &str) -> utopia_cache::Result<Option<CacheValue>> {
        self.trip(format!("load {key}")).await;
        self.inner.load(key, ttl, hash).await
    }
    async fn save(&self, key: &str, data: &CacheValue, hash: &str, ttl: i64) -> utopia_cache::Result<bool> {
        self.trip(format!("save {key}")).await;
        self.inner.save(key, data, hash, ttl).await
    }
    async fn touch(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        self.inner.touch(key, hash).await
    }
    async fn list(&self, key: &str) -> utopia_cache::Result<Vec<String>> {
        self.inner.list(key).await
    }
    async fn purge(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        self.trip(format!("purge {key}")).await;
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
        self.trip(format!("version {key}")).await;
        self.inner.version(key).await
    }
    async fn load_versioned(&self, key: &str) -> utopia_cache::Result<utopia_cache::Snapshot> {
        self.inner.load_versioned(key).await
    }
    async fn compare_and_swap(
        &self,
        key: &str,
        data: &CacheValue,
        hash: &str,
        version: &str,
    ) -> utopia_cache::Result<Option<String>> {
        self.trip(format!("cas {key}")).await;
        self.inner.compare_and_swap(key, data, hash, version).await
    }
}

const B1: &str = "/v1/databases/legacy/collections/books/documents/b1";
const BOOKS: &str = "/v1/databases/legacy/collections/books/documents";

#[utopia_async::test]
async fn a_read_waits_on_one_cache_round_trip() {
    let cache = Arc::new(Trips::default());
    let stack = stack_with_cache("round-trips", cache.clone()).await;
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    for (target, headers, operations) in [
        // The project's generation; the definitions and documents of the database, the
        // collection and the document.
        (B1, &keyed[..], 7),
        // The definition is read for the find, then for the count.
        (BOOKS, &keyed[..], 7),
        // Ada's user too.
        (B1, &[ADA][..], 9),
    ] {
        for _ in 0..3 {
            assert_eq!(stack.get(target, headers).await.status, 200, "{target}");
        }
        support::settle().await;
        cache.take();
        let answer = stack.get(target, headers).await;
        assert_eq!(answer.status, 200, "{target}");
        let (made, rounds) = cache.take();
        assert_eq!(made.len(), operations, "{target}: {made:#?}");
        assert_eq!(rounds, 1, "{target}: {made:#?}");
    }
    remove_databases("round-trips");
}
