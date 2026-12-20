//! The cache round trips a document read and a list make once the process knows the project,
//! the database and the collection: every load starts while the project's generation is
//! checked (`Labels::read_ahead`), so the request waits on one round trip, as many loads as
//! before.

mod support;

use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use appwrite_core::Result;
use appwrite_core::config::Config;
use appwrite_core::database::Project;
use appwrite_core::platform::{BoxFuture, Context, Hooks, ProjectPhase};
use appwrite_core::queue::Publisher;
use php_std::types::Value as CacheValue;
use support::{
    ADA, Arguments, Commands, Stack, key, platform_with, pools, recording_redis, remove_databases, seed,
    stack_with_cache,
};
use utopia_cache::{Adapter, Memory};
use utopia_database::database::Hook;
use utopia_database::hook::Transform;
use utopia_database::{Database, Event};

/// A memory cache that answers each operation after a network round trip, counting the
/// operations and the rounds of them made one after another.
#[derive(Default)]
struct Trips {
    inner: Memory,
    operations: Mutex<Vec<String>>,
    /// An operation that starts after another one ended is a round later than it.
    rounds: AtomicUsize,
}

impl Trips {
    async fn trip(&self, what: String) {
        self.operations.lock().unwrap().push(what);
        let round = self.rounds.load(SeqCst) + 1;
        utopia_async::sleep(Duration::from_millis(20)).await;
        self.rounds.fetch_max(round, SeqCst);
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

/// An edition whose hook reads a platform document for every request, as it would the project's
/// organization, and starts that load ahead when told to.
struct Edition {
    ahead: bool,
    statements: Arc<Statements>,
}

/// The statements run on the platform's and the project's databases.
#[derive(Default)]
struct Statements(Mutex<Vec<String>>);

impl Statements {
    /// How many ran since the last call.
    fn take(&self) -> usize {
        std::mem::take(&mut *self.0.lock().unwrap()).len()
    }
}

impl Transform for Statements {
    fn transform(&self, _event: Event, query: String) -> utopia_database::Result<String> {
        self.0.lock().unwrap().push(query.clone());
        Ok(query)
    }
}

impl Hooks for Edition {
    fn platform_hooks(&self, _config: &Config, _publisher: &Publisher) -> Vec<Hook> {
        vec![Hook::transform(self.statements.clone())]
    }

    fn database(&self, _context: &Context, db: &Database) -> Result<()> {
        db.add_hook(Hook::transform(self.statements.clone()))?;
        Ok(())
    }

    fn read_ahead<'a>(&'a self, project: &'a Project, platform_db: &'a Database) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            if self.ahead {
                platform_db.read_ahead_document("projects", &project.id).await;
            }
        })
    }

    fn project<'a>(&'a self, phase: ProjectPhase<'a>) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let id = phase.project().id.clone();
            let db = phase.platform_db;
            let read = db.authorization().skip(db.get_document("projects", &id, Vec::new(), false)).await?;
            assert_eq!(read.id(), id);
            Ok(())
        })
    }
}

/// What an edition's hook starts ahead shares the request's one round trip, with as many loads
/// as before. With nothing cached it runs the same statements.
#[utopia_async::test]
async fn an_editions_loads_share_the_round_trip() {
    let mut cold = Vec::new();
    for (ahead, rounds) in [(false, 2), (true, 1)] {
        let test = format!("round-trips-edition-{ahead}");
        let cache = Arc::new(Trips::default());
        let pools = pools(&test).await;
        let seeded = seed(&pools).await;
        let sent = Arguments::default();
        let redis = recording_redis(Commands::default(), sent.clone());
        let statements = Arc::new(Statements::default());
        let edition = Arc::new(Edition { ahead, statements: statements.clone() });
        let platform = platform_with(&pools, cache.clone(), redis, None, "self-hosted", edition)
            .await
            .module(&appwrite_databases::Databases);
        let stack = Stack { platform, seeded, sent };
        let key = key(&["documents.read"]);
        for _ in 0..3 {
            assert_eq!(stack.get(B1, &[("x-appwrite-key", key.as_str())]).await.status, 200);
        }
        support::settle().await;
        cache.take();
        assert_eq!(stack.get(B1, &[("x-appwrite-key", key.as_str())]).await.status, 200);
        let (made, waited) = cache.take();
        // The seven of a read, and the definition and the document of the edition's.
        assert_eq!(made.len(), 9, "{made:#?}");
        assert_eq!(waited, rounds, "{made:#?}");

        support::settle().await;
        cache.inner.flush().await.unwrap();
        statements.take();
        assert_eq!(stack.get(B1, &[("x-appwrite-key", key.as_str())]).await.status, 200);
        support::settle().await;
        cold.push(statements.take());
        remove_databases(&test);
    }
    assert!(cold[0] > 0);
    assert_eq!(cold[0], cold[1]);
}
