//! Ports of utopia-php/database 8.1.3's pool tests: `Adapter/PoolTest.php`,
//! `PoolTimeoutTest.php`, `Adapter/PoolSyncTest.php`,
//! `Adapter/PoolDelegationTest.php`, `Adapter/PoolHostnameTest.php`,
//! `Adapter/PoolCapabilityTest.php`, `Adapter/PoolCoroutineTransactionTest.php`
//! (coroutines as tasks, children started with `inherit`), the pool
//! parts of `Adapter/LimitsTest.php` and `Adapter/FeatureContractTest.php`,
//! and `Adapter/ReadWritePoolTest.php`'s routing. PHP stubs the
//! `Utopia\Pools\Pool` and the pooled adapters; here a real pool hands out
//! a [`probe::Probe`] (a Memory adapter recording what reaches it), and a
//! pool adapter that can be taken down stands in for an unreachable backing.
//!
//! Deferred until the `Database` is ported: the tests that build one
//! (`PoolTest::testDisablingProfilingDetachesPooledConnections`,
//! `PoolCapabilityTest`'s cached and validated reads and its profile test,
//! `PoolDelegationTest::testQueryBuilderReadsTheRowsOfTheBorrowedAdapter`,
//! `PoolHostnameTest::testADatabaseOverAPoolNamesThePoolsHostname`,
//! `PoolAlterLockTest`, `PoolCastingTest`, `ReadWritePoolTest`'s database
//! and cache tests, `ReadWritePoolMetadataTest`, `ReadWritePoolWriteDecisionTest`
//! but its locking find, ported over probes).
//! `PoolParityTest` and `ReadWritePoolRoutingTest` scan PHP sources.
//!
//! Not matched: a capability question on a pool whose first checkout fails
//! answers `false` (the contract's `supports()` cannot fail) where PHP
//! throws the pool's exception; the answer is kept only once a checkout
//! succeeds, as in PHP.

#![cfg(all(feature = "memory", feature = "pool"))]

mod probe;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use probe::Probe;
use utopia_database::adapter::pool::{Lane, Pool, Pooled, ReadWritePool};
use utopia_database::adapter::{
    Adapter, Casting, Connection, Feature, Find, Geometry, Schemaless, Spare, Spatial, Timeouts, with_transaction,
};
use utopia_database::capability::Capability;
use utopia_database::change::Change;
use utopia_database::collection::Collection;
use utopia_database::event::Event;
use utopia_database::hook::{Tenancy, Transform, Write};
use utopia_database::profiler::Profiler;
use utopia_database::relationship::Relationship;
use utopia_database::state::inherit;
use utopia_database::value::{Array, ArrayKey, Str, Value};
use utopia_database::{Document, Kind, Result};
use utopia_pools::Connection as Lent;
use utopia_query::schema::ColumnType;

/// A stack of idle connections that a test can take down: while down it
/// hands out none and every new connection fails (`backing unreachable`).
#[derive(Default)]
struct Backing {
    stack: utopia_pools::Stack<Pooled>,
    down: Arc<AtomicBool>,
}

impl utopia_pools::Adapter<Pooled> for Backing {
    fn initialize(&mut self, size: usize) {
        self.stack.initialize(size);
    }

    fn push(&self, connection: Lent<Pooled>) {
        self.stack.push(connection);
    }

    async fn pop(&self, timeout: Duration) -> Option<Lent<Pooled>> {
        if self.down.load(Ordering::SeqCst) {
            return None;
        }
        self.stack.pop(timeout).await
    }

    fn count(&self) -> usize {
        if self.down.load(Ordering::SeqCst) { 0 } else { self.stack.count() }
    }
}

type Connections = utopia_pools::Pool<Pooled, Backing>;

/// How many connections of `connections` wait to be used again.
fn idle(connections: &Connections) -> usize {
    utopia_pools::Adapter::count(connections.adapter())
}

/// A pool of `size` connections, each the adapter `make` gives.
fn connections_of(
    name: &str,
    size: usize,
    make: impl Fn() -> Arc<dyn Adapter> + Send + Sync + 'static,
) -> (Connections, Arc<AtomicBool>) {
    let down = Arc::new(AtomicBool::new(false));
    let backing = Backing { stack: utopia_pools::Stack::new(), down: down.clone() };
    let flag = down.clone();
    let pool = utopia_pools::Pool::new(
        backing,
        name,
        size,
        move || {
            let refused = flag.load(Ordering::SeqCst);
            let adapter = make();
            async move {
                if refused {
                    return Err(utopia_database::Error::new(Kind::Runtime, "backing unreachable"));
                }
                Ok(Pooled(adapter))
            }
        },
        0.0,
    )
    .unwrap();
    (pool, down)
}

/// A pool whose every connection is `probe`.
fn connections(probe: &Arc<Probe>) -> (Connections, Arc<AtomicBool>) {
    let probe = probe.clone();
    connections_of("memory", 10, move || probe.clone() as Arc<dyn Adapter>)
}

fn handle(connections: Connections) -> Pool<Backing> {
    Pool::new(connections)
}

fn pool(probe: &Arc<Probe>) -> Pool<Backing> {
    handle(connections(probe).0)
}

fn collection(id: &str) -> Collection {
    let mut a = Array::new();
    a.set(ArrayKey::from("$id"), Value::Str(Str::from(id)));
    Collection::from_document(&Document::new(a).unwrap()).unwrap()
}

fn hook_ptrs(hooks: &[Arc<dyn Write>]) -> Vec<*const ()> {
    hooks.iter().map(|h| Arc::as_ptr(h) as *const ()).collect()
}

struct NoHook;
impl Write for NoHook {}

struct Same;
impl Transform for Same {
    fn transform(&self, _event: Event, query: String) -> Result<String> {
        Ok(query)
    }
}

// PoolTest

#[utopia_async::test]
async fn test_delegate_replaces_stateful_write_hook_on_reused_adapter() {
    let probe = Arc::new(Probe::new("memory"));
    probe.add_write_hook(Arc::new(Tenancy::new("old_tenant_column")));
    let pool = pool(&probe);
    let hook: Arc<dyn Write> = Arc::new(Tenancy::new("new_tenant_column"));
    pool.add_write_hook(hook.clone());

    assert!(pool.list().await.unwrap().is_empty());
    assert_eq!(hook_ptrs(&probe.write_hooks()), hook_ptrs(&[hook]));
    assert_eq!(probe.tenant_hook().unwrap().column(), "new_tenant_column");
}

#[utopia_async::test]
async fn test_transaction_replaces_stateful_write_hook_on_reused_adapter() {
    let probe = Arc::new(Probe::new("memory"));
    probe.add_write_hook(Arc::new(NoHook));
    probe.add_write_hook(Arc::new(Tenancy::new("old_tenant_column")));
    let pool = pool(&probe);
    let hook: Arc<dyn Write> = Arc::new(Tenancy::new("new_tenant_column"));
    pool.add_write_hook(hook.clone());

    let committed = with_transaction(&pool, || async { Ok("committed") }).await.unwrap();
    assert_eq!(committed, "committed");
    assert_eq!(hook_ptrs(&probe.write_hooks()), hook_ptrs(&[hook]));
    assert_eq!(probe.tenant_hook().unwrap().column(), "new_tenant_column");
}

/// A transaction's `BEGIN` and `COMMIT`, which no delegated call times, are counted as their
/// own phases in the request's timings (`commit_ms` on the slow-request line).
#[utopia_async::test]
async fn test_transaction_begin_and_commit_are_timed_as_phases() {
    let probe = Arc::new(Probe::new("memory"));
    let pool = pool(&probe);
    let timings = Arc::new(utopia_pools::Timings::default());
    timings.clone().scope(async { with_transaction(&pool, || async { Ok(()) }).await.unwrap() }).await;
    let phases: Vec<(&str, u64)> = timings.phases().iter().map(|p| (p.phase(), p.count())).collect();
    assert!(phases.contains(&(utopia_database::phase::SQL_BEGIN, 1)), "{phases:?}");
    assert!(phases.contains(&(utopia_database::phase::SQL_COMMIT, 1)), "{phases:?}");
}

/// A connection goes back to its pool after a call that failed, and its place is free again after
/// a call dropped while it ran, in a transaction and outside one.
#[utopia_async::test]
async fn test_a_failed_or_dropped_call_leaves_its_pool_whole() {
    let probe = Arc::new(Probe::new("memory"));
    let (connections, _) = connections(&probe);
    let pool = handle(connections.clone());
    let size = connections.size();

    pool.list().await.unwrap();
    assert_eq!((connections.count(), idle(&connections)), (size, 1));

    let refused = || async { Err::<(), _>(utopia_database::Error::database("refused")) };
    with_transaction(&pool, refused).await.unwrap_err();
    assert_eq!((connections.count(), idle(&connections)), (size, 1));

    let endless = || std::future::pending::<utopia_database::Result<()>>();
    let dropped = utopia_async::timeout(Duration::from_millis(20), with_transaction(&pool, endless)).await;
    assert!(dropped.is_err());
    assert_eq!((connections.count(), idle(&connections)), (size, 0));

    probe.slow_reads(Duration::from_secs(5));
    let dropped =
        utopia_async::timeout(Duration::from_millis(20), pool.count(&collection("movies"), vec![], None)).await;
    assert!(dropped.is_err());
    assert_eq!((connections.count(), idle(&connections)), (size, 0));
}

/// A request's connections count for the time they were held: a transaction from its start to
/// its end, whatever it calls, a call that fails, and one dropped while it runs.
#[utopia_async::test]
async fn test_held_connections_are_timed_by_what_they_were_held_for() {
    let ms = Duration::from_millis;
    let probe = Arc::new(Probe::new("memory"));
    let pool = pool(&probe);
    let held = |timings: &utopia_pools::Timings, hold: utopia_pools::Hold| -> Duration {
        timings.seconds().iter().filter(|second| second.hold() == hold).map(|second| second.held()).sum()
    };

    let timings = Arc::new(utopia_pools::Timings::default());
    let body = || async {
        pool.list().await?;
        utopia_async::sleep(ms(30)).await;
        Err::<(), _>(utopia_database::Error::database("refused"))
    };
    timings.clone().scope(async { with_transaction(&pool, body).await.unwrap_err() }).await;
    assert!(held(&timings, utopia_pools::Hold::Transaction) >= ms(30), "{:?}", timings.seconds());
    assert_eq!(held(&timings, utopia_pools::Hold::Read), Duration::ZERO, "{:?}", timings.seconds());

    let timings = Arc::new(utopia_pools::Timings::default());
    let endless = || std::future::pending::<utopia_database::Result<()>>();
    let dropped = timings.clone().scope(with_transaction(&pool, endless));
    assert!(utopia_async::timeout(ms(30), dropped).await.is_err());
    assert!(held(&timings, utopia_pools::Hold::Transaction) >= ms(20), "{:?}", timings.seconds());

    let timings = Arc::new(utopia_pools::Timings::default());
    timings.clone().scope(async { pool.list().await.unwrap() }).await;
    assert!(held(&timings, utopia_pools::Hold::Read) > Duration::ZERO, "{:?}", timings.seconds());
    assert!(timings.seconds().iter().all(|second| second.pool() == timings.pools()[0].name()));
}

/// A transaction's phases on an adapter running one transaction per attempt (Mongo's sessions).
#[utopia_async::test]
async fn test_session_transaction_begin_and_commit_are_timed_as_phases() {
    let mut probe = Probe::new("memory");
    probe.with_sessions = true;
    let probe = Arc::new(probe);
    let pool = pool(&probe);
    let timings = Arc::new(utopia_pools::Timings::default());
    timings.clone().scope(async { with_transaction(&pool, || async { Ok(()) }).await.unwrap() }).await;
    let phases: Vec<(&str, u64)> = timings.phases().iter().map(|p| (p.phase(), p.count())).collect();
    assert!(phases.contains(&(utopia_database::phase::SQL_BEGIN, 1)), "{phases:?}");
    assert!(phases.contains(&(utopia_database::phase::SQL_COMMIT, 1)), "{phases:?}");
}

#[utopia_async::test]
async fn test_delegate_and_transaction_remove_a_write_hook_removed_from_the_pool() {
    let probe = Arc::new(Probe::new("memory"));
    let pool = pool(&probe);
    let hook: Arc<dyn Write> = Arc::new(NoHook);
    pool.add_write_hook(hook.clone());
    pool.list().await.unwrap();
    assert_eq!(hook_ptrs(&probe.write_hooks()), hook_ptrs(std::slice::from_ref(&hook)));

    pool.remove_write_hook(&hook);
    pool.list().await.unwrap();
    assert!(probe.write_hooks().is_empty());

    pool.add_write_hook(hook.clone());
    with_transaction(&pool, || async { Ok(()) }).await.unwrap();
    assert_eq!(hook_ptrs(&probe.write_hooks()), hook_ptrs(std::slice::from_ref(&hook)));
    pool.remove_write_hook(&hook);
    with_transaction(&pool, || async { Ok(()) }).await.unwrap();
    assert!(probe.write_hooks().is_empty());
}

#[utopia_async::test]
async fn test_pinned_adapter_resyncs_tenant_and_database_before_delegated_call() {
    let probe = Arc::new(Probe::new("memory"));
    probe.set_database("old_db");
    probe.set_namespace("old_ns");
    probe.set_tenant(Value::Int(1));
    let pool = pool(&probe);
    pool.set_database("old_db");
    pool.set_namespace("old_ns");
    pool.set_tenant(Value::Int(1));

    with_transaction(&pool, || async {
        pool.set_database("new_db");
        pool.set_namespace("new_ns");
        pool.set_tenant(Value::Int(2));
        assert!(pool.list().await?.is_empty());
        assert_eq!(probe.database(), "new_db");
        assert_eq!(probe.namespace(), "new_ns");
        assert_eq!(probe.tenant(), Value::Int(2));
        Ok(())
    })
    .await
    .unwrap();
}

#[utopia_async::test]
async fn test_memory_pool_delegates_without_requiring_timeouts() {
    let probe = Arc::new(Probe::new("memory"));
    assert!(pool(&probe).list().await.unwrap().is_empty());
}

#[utopia_async::test]
async fn test_shared_indexes_are_the_borrowed_adapters() {
    let probe = Arc::new(Probe::new("memory"));
    let pool = pool(&probe);
    pool.set_shared_tables(true);
    pool.set_tenant(Value::Int(1));
    pool.create_collection("_metadata", &[], &[]).await.unwrap();
    for (tenant, indexes) in [(1, r#"[{"$id":"own"}]"#), (2, r#"[{"$id":"Listed"},{"$id":"titled"}]"#)] {
        let mut definition = Array::new();
        definition.set(ArrayKey::from("$id"), Value::Str(Str::from("books")));
        definition.set(ArrayKey::from("$tenant"), Value::Int(tenant));
        definition.set(ArrayKey::from("indexes"), Value::Str(Str::from(indexes)));
        pool.create_document(&collection("_metadata"), Document::new(definition).unwrap()).await.unwrap();
    }
    probe.clear_calls();

    assert_eq!(pool.shared_indexes("books", &Value::Int(1)).await.unwrap(), ["listed", "titled"]);
    assert_eq!(pool.shared_indexes("books", &Value::Int(2)).await.unwrap(), ["own"]);
    assert_eq!(probe.calls(), ["getSharedIndexes", "getSharedIndexes"]);
}

#[utopia_async::test]
async fn test_defined_attributes_support_propagates_across_borrowed_adapters() {
    let first = Arc::new(Probe::new("first").schemaless());
    let second = Arc::new(Probe::new("second").schemaless());
    let queue = Mutex::new(vec![second.clone() as Arc<dyn Adapter>, first.clone() as Arc<dyn Adapter>]);
    let (connections, _) = connections_of("mongo", 1, move || queue.lock().unwrap().pop().unwrap());
    let pool = handle(connections);
    pool.set_schemaless(true);

    assert!(!pool.supports(Capability::DefinedAttributes));
    assert!(pool.is_schemaless());
    assert!(!first.supports(Capability::DefinedAttributes));
    // A pool of one keeps reusing the connection it made; the second was never needed.
    assert!(second.supports(Capability::DefinedAttributes));
}

#[utopia_async::test]
async fn test_memory_pool_set_timeout_refuses_when_the_timeout_would_be_applied() {
    let probe = Arc::new(Probe::new("memory"));
    let pool = pool(&probe);
    pool.set_timeout(1000, Event::All).unwrap();
    assert_eq!(pool.timeout(Event::All), 1000);

    let error = pool.list().await.unwrap_err();
    assert_eq!(error.kind(), Kind::Database);
    assert_eq!(error.message(), "Adapter does not support timeouts");
}

#[utopia_async::test]
async fn test_missing_feature_throws() {
    let probe = Arc::new(Probe::new("memory"));
    let pool = pool(&probe);
    assert!(pool.upserts().is_none());
    let error = utopia_database::adapter::Upserts::upsert_documents(&pool, &collection("x"), vec![], Some("id"))
        .await
        .unwrap_err();
    assert_eq!(error.kind(), Kind::Database);
    assert_eq!(error.message(), "Adapter does not support upserts");
}

#[utopia_async::test]
async fn test_timeout_raised_while_pinned_reaches_the_pinned_connection() {
    let probe = Arc::new(Probe::new("memory").timeouts());
    let pool = pool(&probe);
    with_transaction(&pool, || async {
        pool.set_timeout(300_000, Event::All)?;
        assert_eq!(
            probe.timeout(Event::All),
            300_000,
            "The connection the open transaction runs on must get the new bound"
        );
        Ok(())
    })
    .await
    .unwrap();
}

#[utopia_async::test]
async fn test_borrowed_and_pinned_adapters_do_not_keep_the_profiler() {
    let probe = Arc::new(Probe::new("memory"));
    let pool = pool(&probe);
    let profiler = Arc::new(Profiler::new());
    pool.set_profiler(Some(profiler.clone()));

    assert!(pool.ping().await.unwrap());
    assert!(
        Arc::ptr_eq(probe.last().profiler.as_ref().unwrap(), &profiler),
        "The borrowed connection must profile the call it served"
    );
    assert!(probe.profiler().is_none(), "The connection went back to the pool still holding the handle's profiler");

    assert!(with_transaction(&pool, || pool.ping()).await.unwrap());
    assert!(Arc::ptr_eq(probe.last().profiler.as_ref().unwrap(), &profiler));
    assert!(probe.profiler().is_none());
}

/// A pool that lends no connection in time fails the call with its `\Exception` as PHP lets it
/// through, marked so the API can tell it apart; a backing that refuses a new connection does not.
#[utopia_async::test]
async fn test_an_exhausted_pool_fails_the_call_with_its_exception_marked() {
    let probe = Arc::new(Probe::new("memory"));
    let (connections, down) = connections_of("busy", 1, move || probe.clone() as Arc<dyn Adapter>);
    let held = connections.pop().await.unwrap();
    let pool = handle(connections.clone());
    let error = pool.list().await.unwrap_err();
    assert_eq!(error.kind(), Kind::Exception);
    assert_eq!(error.code(), 0);
    assert_eq!(error.message(), "Pool 'busy' could not provide a connection within 0s (size 1, active 1, idle 0)");
    assert!(utopia_database::adapter::pool::is_exhausted(&error));
    assert_eq!(error.pool(), Some("busy"));
    connections.destroy(&held);
    down.store(true, Ordering::SeqCst);
    let refused = pool.list().await.unwrap_err();
    assert!(!utopia_database::adapter::pool::is_exhausted(&refused));
    let wrapped = utopia_database::Error::database("list failed").with_previous(refused);
    assert_eq!(wrapped.pool(), Some("busy"), "a wrapped failure still names its pool");
}

/// Within a request's [`tracking_writes`], a read leaves it clean, a write that got a connection
/// may have applied something, and one refused for an exhausted pool did not; outside one, every
/// call may have.
#[utopia_async::test]
async fn test_a_write_that_got_a_connection_may_have_applied() {
    use utopia_database::adapter::pool::{may_have_applied, tracking_writes};
    let probe = Arc::new(Probe::new("memory"));
    let (connections, _) = connections_of("tracked", 1, move || probe.clone() as Arc<dyn Adapter>);
    let pool = handle(connections.clone());
    assert!(may_have_applied());
    tracking_writes(async {
        pool.list().await.unwrap();
        assert!(!may_have_applied(), "a read");
        let held = connections.pop().await.unwrap();
        pool.delete("gone").await.unwrap_err();
        assert!(!may_have_applied(), "refused for an exhausted pool");
        connections.reclaim(&held);
        let _ = pool.delete("gone").await;
        assert!(may_have_applied(), "a write that got a connection");
    })
    .await;
}

/// A read that goes to the write pool stores nothing: one for another permission than read, or
/// one that locks what it reads, leaves the request clean, and a write after it does not.
#[utopia_async::test]
async fn test_a_read_on_the_write_pool_has_applied_nothing() {
    use utopia_database::PermissionType;
    use utopia_database::adapter::pool::{may_have_applied, tracking_writes};
    let probe = Arc::new(Probe::new("memory"));
    let (connections, _) = connections_of("read-for-update", 1, move || probe.clone() as Arc<dyn Adapter>);
    let pool = handle(connections);
    let books = collection("books");
    tracking_writes(async {
        let _ = pool.find(&books, vec![], Find { for_permission: PermissionType::Update, ..Find::default() }).await;
        assert!(!may_have_applied(), "a find for update permission");
        let _ = pool.find(&books, vec![], Find { for_update: true, ..Find::default() }).await;
        assert!(!may_have_applied(), "a find that locks");
        let _ = pool.get_document(&books, "b", vec![], true).await;
        assert!(!may_have_applied(), "a document read that locks");
        let _ = pool.delete_document(&books, "b").await;
        assert!(may_have_applied(), "a write that got a connection");
    })
    .await;
}

/// In a transaction the outermost commit decides: a rollback leaves the request as it was, also
/// one of a nested call, and a commit that may be stored is never forgotten.
#[utopia_async::test]
async fn test_a_transaction_may_have_applied_once_it_commits() {
    use utopia_database::Error;
    use utopia_database::adapter::pool::{may_have_applied, tracking_writes};
    let probe = Arc::new(Probe::new("memory"));
    let pool = pool(&probe);
    let books = collection("books");
    let refused = || Error::new(Kind::Runtime, "refused");
    let rolled_back = || {
        with_transaction(&pool, || async {
            let _ = pool.delete_document(&books, "b").await;
            assert!(pool.in_transaction());
            Err::<(), _>(refused())
        })
    };

    tracking_writes(async {
        rolled_back().await.unwrap_err();
        assert!(!may_have_applied(), "a rollback");

        let nested = with_transaction(&pool, || async {
            with_transaction(&pool, || async {
                let _ = pool.delete_document(&books, "b").await;
                Ok(())
            })
            .await?;
            assert!(!may_have_applied(), "a nested transaction");
            Err::<(), _>(refused())
        });
        nested.await.unwrap_err();
        assert!(!may_have_applied(), "a rollback around a nested transaction");

        probe.fail_commits(vec![Error::transaction("the connection no longer holds the transaction"); 3]);
        with_transaction(&pool, || async { Ok(()) }).await.unwrap_err();
        assert!(!may_have_applied(), "commits that stored nothing");

        with_transaction(&pool, || async { Ok(()) }).await.unwrap();
        assert!(may_have_applied(), "a commit");
        rolled_back().await.unwrap_err();
        assert!(may_have_applied(), "a rollback after a commit");
    })
    .await;

    tracking_writes(async {
        probe.fail_commits(vec![Error::unconfirmed("the commit could not be confirmed")]);
        let error = with_transaction(&pool, || async { Ok(()) }).await.unwrap_err();
        assert_eq!(error.kind(), Kind::Unconfirmed);
        assert!(may_have_applied(), "an unconfirmed commit");
    })
    .await;

    tracking_writes(async {
        let schema = with_transaction(&pool, || async {
            let _ = pool.create("schema").await;
            Err::<(), _>(refused())
        });
        schema.await.unwrap_err();
        assert!(may_have_applied(), "a schema change, which MySQL and MariaDB commit at once");
    })
    .await;
}

// PoolTimeoutTest

#[utopia_async::test]
async fn test_set_timeout_does_not_open_a_connection() {
    let opened = Arc::new(AtomicUsize::new(0));
    let counter = opened.clone();
    let (connections, down) = connections_of("unreachable", 1, move || {
        counter.fetch_add(1, Ordering::SeqCst);
        Arc::new(Probe::new("x")) as Arc<dyn Adapter>
    });
    down.store(true, Ordering::SeqCst);
    let pool = handle(connections);
    pool.set_timeout(300_000, Event::All).unwrap();
    assert_eq!(opened.load(Ordering::SeqCst), 0);
    assert_eq!(pool.timeout(Event::All), 300_000);
}

#[utopia_async::test]
async fn test_timeout_is_applied_to_every_checkout() {
    let probe = Arc::new(Probe::new("memory").timeouts());
    let pool = pool(&probe);
    pool.set_timeout(300_000, Event::All).unwrap();
    pool.list().await.unwrap();
    assert_eq!(probe.recorded_timeouts(), [(Event::All, 300_000)]);
    probe.set_recorded_timeouts(Vec::new());
    pool.list().await.unwrap();
    assert_eq!(probe.recorded_timeouts(), [(Event::All, 300_000)]);
}

#[utopia_async::test]
async fn test_cleared_timeout_is_cleared_on_every_checkout() {
    let probe = Arc::new(Probe::new("memory").timeouts());
    let pool = pool(&probe);
    pool.set_timeout(300_000, Event::All).unwrap();
    pool.list().await.unwrap();
    pool.clear_timeout(Event::All);
    pool.list().await.unwrap();
    assert!(probe.recorded_timeouts().is_empty());
    assert_eq!(probe.timeout(Event::All), 0);
    assert_eq!(pool.timeout(Event::All), 0);
}

#[utopia_async::test]
async fn test_per_event_timeout_reaches_the_connection() {
    let probe = Arc::new(Probe::new("memory").timeouts());
    let pool = pool(&probe);
    pool.set_timeout(300_000, Event::All).unwrap();
    pool.set_timeout(5000, Event::DocumentRead).unwrap();
    pool.list().await.unwrap();
    assert_eq!(probe.recorded_timeouts(), [(Event::DocumentRead, 5000), (Event::All, 300_000)]);
    assert_eq!(probe.timeout(Event::DocumentFind), 300_000);
}

#[utopia_async::test]
async fn test_clearing_one_event_leaves_the_global_timeout_in_place() {
    let probe = Arc::new(Probe::new("memory").timeouts());
    let pool = pool(&probe);
    pool.set_timeout(300_000, Event::All).unwrap();
    pool.set_timeout(5000, Event::DocumentRead).unwrap();
    pool.clear_timeout(Event::DocumentRead);
    pool.list().await.unwrap();
    assert_eq!(probe.recorded_timeouts(), [(Event::All, 300_000)]);
    assert_eq!(pool.timeout(Event::All), 300_000);
}

#[utopia_async::test]
async fn test_handle_with_no_timeout_resets_the_connection_it_is_given() {
    let probe = Arc::new(Probe::new("memory").timeouts());
    let (connections, _) = connections(&probe);
    let bounded = handle(connections.clone());
    bounded.set_timeout(5000, Event::All).unwrap();
    bounded.list().await.unwrap();
    let unbounded = handle(connections);
    unbounded.list().await.unwrap();
    assert!(
        probe.recorded_timeouts().is_empty(),
        "A handle that asked for no timeout must not run under the last holder's"
    );
    assert_eq!(probe.timeout(Event::All), 0);
}

#[utopia_async::test]
async fn test_clearing_every_timeout_drops_per_event_entries_too() {
    let probe = Arc::new(Probe::new("memory").timeouts());
    let pool = pool(&probe);
    pool.set_timeout(300_000, Event::All).unwrap();
    pool.set_timeout(5000, Event::DocumentRead).unwrap();
    pool.clear_timeout(Event::All);
    pool.list().await.unwrap();
    assert!(probe.recorded_timeouts().is_empty());
    assert_eq!(pool.timeout(Event::All), 0);
}

#[utopia_async::test]
async fn test_timeout_changed_inside_a_transaction_reaches_the_pinned_connection() {
    let probe = Arc::new(Probe::new("memory").timeouts());
    let pool = pool(&probe);
    pool.set_timeout(5000, Event::All).unwrap();
    let (raised, cleared) = with_transaction(&pool, || async {
        pool.set_timeout(300_000, Event::All)?;
        let raised = probe.recorded_timeouts();
        pool.clear_timeout(Event::All);
        Ok((raised, probe.recorded_timeouts()))
    })
    .await
    .unwrap();
    assert_eq!(raised, [(Event::All, 300_000)]);
    assert!(cleared.is_empty());
}

#[utopia_async::test]
async fn test_zero_is_held_as_no_timeout() {
    let probe = Arc::new(Probe::new("memory").timeouts());
    let pool = pool(&probe);
    pool.set_timeout(0, Event::All).unwrap();
    pool.list().await.unwrap();
    assert!(probe.recorded_timeouts().is_empty());
    assert_eq!(pool.timeout(Event::All), 0);
}

// PoolSyncTest

fn sync_pool() -> (Pool<Backing>, Arc<Probe>, Arc<Profiler>, Arc<dyn Transform>) {
    let probe = Arc::new(Probe::new("memory").timeouts().schemaless());
    let pool = pool(&probe);
    let profiler = Arc::new(Profiler::new());
    let first: Arc<dyn Transform> = Arc::new(Same);
    pool.set_namespace("before");
    pool.set_tenant(Value::Int(1));
    pool.set_metadata("request", Value::Str("a".into()));
    pool.add_transform("first", first.clone());
    pool.set_schemaless(false);
    pool.set_profiler(Some(profiler.clone()));
    pool.set_timeout(100, Event::All).unwrap();
    (pool, probe, profiler, first)
}

/// What a change is observed as on a snapshot, for comparison.
fn observe(snapshot: &probe::Snapshot, what: &str) -> String {
    match what {
        "metadata" => format!("{:?}", snapshot.metadata),
        "transforms" => format!(
            "{:?}",
            snapshot
                .transforms
                .iter()
                .map(|(n, t)| (n.clone(), Arc::as_ptr(t) as *const () as usize))
                .collect::<Vec<_>>()
        ),
        "schemaless" => snapshot.schemaless.to_string(),
        "profiler" => format!("{:?}", snapshot.profiler.as_ref().map(|p| Arc::as_ptr(p) as usize)),
        "tenant" => format!("{:?}", snapshot.tenant),
        "namespace" => snapshot.namespace.clone(),
        "timeouts" => format!("{:?}", snapshot.timeouts),
        other => panic!("{other}"),
    }
}

/// A change, what it is observed as, and the expected observation.
type SyncChange = (&'static str, Box<dyn Fn(&Pool<Backing>) + Send + Sync>, &'static str, String);

/// `PoolSyncTest::changes()`: a change, what it is observed as, and the
/// expected observation.
fn changes(second: &Arc<dyn Transform>, other: &Arc<Profiler>, first: &Arc<dyn Transform>) -> Vec<SyncChange> {
    let (s1, s2, s3) = (second.clone(), second.clone(), other.clone());
    let f = first.clone();
    vec![
        (
            "metadata added",
            Box::new(|p: &Pool<Backing>| p.set_metadata("trace", Value::Str("b".into()))),
            "metadata",
            format!(
                "{:?}",
                vec![("request".to_owned(), Value::Str("a".into())), ("trace".to_owned(), Value::Str("b".into()))]
            ),
        ),
        (
            "metadata replaced",
            Box::new(|p: &Pool<Backing>| p.set_metadata("request", Value::Str("c".into()))),
            "metadata",
            format!("{:?}", vec![("request".to_owned(), Value::Str("c".into()))]),
        ),
        ("metadata reset", Box::new(|p: &Pool<Backing>| p.reset_metadata()), "metadata", "[]".to_owned()),
        (
            "transform added",
            Box::new(move |p: &Pool<Backing>| p.add_transform("second", s1.clone())),
            "transforms",
            format!(
                "{:?}",
                vec![
                    ("first".to_owned(), Arc::as_ptr(&f) as *const () as usize),
                    ("second".to_owned(), Arc::as_ptr(second) as *const () as usize)
                ]
            ),
        ),
        (
            "transform replaced",
            Box::new(move |p: &Pool<Backing>| p.add_transform("first", s2.clone())),
            "transforms",
            format!("{:?}", vec![("first".to_owned(), Arc::as_ptr(second) as *const () as usize)]),
        ),
        ("transform removed", Box::new(|p: &Pool<Backing>| p.remove_transform("first")), "transforms", "[]".to_owned()),
        ("schemaless", Box::new(|p: &Pool<Backing>| p.set_schemaless(true)), "schemaless", "true".to_owned()),
        (
            "profiler replaced",
            Box::new(move |p: &Pool<Backing>| p.set_profiler(Some(s3.clone()))),
            "profiler",
            format!("{:?}", Some(Arc::as_ptr(other) as usize)),
        ),
        ("profiler removed", Box::new(|p: &Pool<Backing>| p.set_profiler(None)), "profiler", "None".to_owned()),
        ("tenant", Box::new(|p: &Pool<Backing>| p.set_tenant(Value::Int(2))), "tenant", format!("{:?}", Value::Int(2))),
        ("namespace", Box::new(|p: &Pool<Backing>| p.set_namespace("after")), "namespace", "after".to_owned()),
        (
            "timeout replaced",
            Box::new(|p: &Pool<Backing>| p.set_timeout(250, Event::All).unwrap()),
            "timeouts",
            format!("{:?}", vec![(Event::All, 250i64)]),
        ),
        (
            "timeout per event",
            Box::new(|p: &Pool<Backing>| p.set_timeout(50, Event::DocumentFind).unwrap()),
            "timeouts",
            format!("{:?}", vec![(Event::DocumentFind, 50i64), (Event::All, 100)]),
        ),
        ("timeout cleared", Box::new(|p: &Pool<Backing>| p.clear_timeout(Event::All)), "timeouts", "[]".to_owned()),
    ]
}

#[utopia_async::test]
async fn test_borrowed_pinned_and_later_calls_see_the_change() {
    let second: Arc<dyn Transform> = Arc::new(Same);
    let other = Arc::new(Profiler::new());
    for mode in ["borrowed", "pinned", "after the transaction", "next transaction"] {
        let (_, _, _, first) = sync_pool();
        for (name, change, what, expected) in changes(&second, &other, &first) {
            let (pool, probe, _, first_of_pool) = sync_pool();
            // The expected transforms name this pool's own first transform.
            let expected = expected.replace(
                &format!("{}", Arc::as_ptr(&first) as *const () as usize),
                &format!("{}", Arc::as_ptr(&first_of_pool) as *const () as usize),
            );
            let change = |p: &Pool<Backing>| change(p);
            match mode {
                "borrowed" => {
                    pool.ping().await.unwrap();
                    assert_ne!(
                        observe(&probe.last(), what),
                        expected,
                        "{name}: the change must differ from the starting state"
                    );
                    change(&pool);
                    pool.ping().await.unwrap();
                }
                "pinned" => {
                    with_transaction(&pool, || async {
                        pool.ping().await?;
                        change(&pool);
                        pool.ping().await
                    })
                    .await
                    .unwrap();
                    let snapshots = probe.snapshots.lock().unwrap().clone();
                    assert_eq!(snapshots.len(), 2, "{name}");
                    assert_ne!(observe(&snapshots[0], what), expected, "{name}");
                }
                "after the transaction" => {
                    with_transaction(&pool, || async {
                        pool.ping().await?;
                        change(&pool);
                        Ok(())
                    })
                    .await
                    .unwrap();
                    pool.ping().await.unwrap();
                }
                _ => {
                    with_transaction(&pool, || pool.ping()).await.unwrap();
                    change(&pool);
                    with_transaction(&pool, || pool.ping()).await.unwrap();
                }
            }
            assert_eq!(observe(&probe.last(), what), expected, "{mode}: {name}");
        }
    }
}

#[utopia_async::test]
async fn test_a_connections_own_change_does_not_reach_the_next_call() {
    let other = Arc::new(Profiler::new());
    let second: Arc<dyn Transform> = Arc::new(Same);
    type Mutation = Box<dyn Fn(&Probe) + Send + Sync>;
    let mutations: Vec<(&str, Arc<Mutation>)> = vec![
        ("state added", {
            let (other, second) = (other.clone(), second.clone());
            Arc::new(Box::new(move |c: &Probe| {
                c.set_metadata("leak", Value::Bool(true));
                c.add_transform("leak", second.clone());
                c.set_schemaless(true);
                c.set_profiler(Some(other.clone()));
                c.set_timeout(250, Event::All).unwrap();
            }) as Mutation)
        }),
        (
            "state removed",
            Arc::new(Box::new(|c: &Probe| {
                c.reset_metadata();
                c.reset_transforms();
                c.set_profiler(None);
                c.clear_timeout(Event::All);
            }) as Mutation),
        ),
        ("state replaced", {
            let second = second.clone();
            Arc::new(Box::new(move |c: &Probe| {
                c.set_metadata("request", Value::Str("leak".into()));
                c.add_transform("first", second.clone());
            }) as Mutation)
        }),
    ];
    for (name, mutation) in mutations {
        for pinned in [false, true] {
            let (pool, probe, _, _) = sync_pool();
            let m = mutation.clone();
            if pinned {
                with_transaction(&pool, || {
                    let m = m.clone();
                    let probe = probe.clone();
                    let pool = &pool;
                    async move {
                        probe.mutate_on_next_ping(move |c| m(c));
                        pool.ping().await?;
                        pool.ping().await
                    }
                })
                .await
                .unwrap();
            } else {
                probe.mutate_on_next_ping(move |c| m(c));
                pool.ping().await.unwrap();
                pool.ping().await.unwrap();
            }
            let snapshots = probe.snapshots.lock().unwrap().clone();
            assert_eq!(snapshots.len(), 2);
            for what in ["metadata", "transforms", "schemaless", "profiler", "tenant", "namespace", "timeouts"] {
                assert_eq!(
                    observe(&snapshots[0], what),
                    observe(&snapshots[1], what),
                    "{name} (pinned: {pinned}): {what}"
                );
            }
        }
    }
}

// PoolDelegationTest

#[utopia_async::test]
async fn test_each_missing_feature_names_itself() {
    let probe = Arc::new(Probe::new("memory"));
    let pool = pool(&probe);
    use utopia_database::adapter::{Casting, QueryBuilder, RawQuery, Relationships, Spatial, Upserts};
    let check = |result: Result<()>, message: &str| {
        let error = result.unwrap_err();
        assert_eq!(error.kind(), Kind::Database);
        assert_eq!(error.message(), message);
    };
    check(
        RawQuery::raw_query(&pool, "SELECT 1", utopia_query::Array::new()).await.map(|_| ()),
        "Adapter does not support raw queries",
    );
    check(QueryBuilder::builder(&pool).map(|_| ()), "Adapter does not support query builder");
    check(QueryBuilder::schema(&pool).map(|_| ()), "Adapter does not support query builder");
    check(
        Spatial::decode(&pool, b"", utopia_query::schema::ColumnType::Point).map(|_| ()),
        "Adapter does not support spatial",
    );
    check(
        Casting::cast_before(&pool, &collection("x"), Document::empty()).map(|_| ()),
        "Adapter does not support casting",
    );
    check(
        Casting::cast_after(&pool, &collection("x"), vec![Document::empty()]).map(|_| ()),
        "Adapter does not support casting",
    );
    check(Casting::cast_datetime(&pool, "2026-01-01").map(|_| ()), "Adapter does not support casting");
    check(
        Upserts::upsert_document(&pool, &collection("x"), Change::default()).await.map(|_| ()),
        "Adapter does not support upserts",
    );
    // The probe has a connection and relationships; a plain Memory pool has no connection.
    let memory = handle(
        connections_of("plain", 1, || Arc::new(utopia_database::adapter::memory::Memory::new()) as Arc<dyn Adapter>).0,
    );
    check(Connection::id(&memory).await.map(|_| ()), "Adapter does not support connections");
    assert!(
        Relationships::create_relationship(&pool, "books", &Relationship::one_to_one("authors").key("author"))
            .await
            .unwrap()
    );
}

#[utopia_async::test]
async fn test_metadata_entries_reach_the_borrowed_adapter() {
    let probe = Arc::new(Probe::new("memory"));
    probe.set_metadata("stale", Value::Str("entry".into()));
    let pool = pool(&probe);
    pool.set_metadata("request", Value::Str("r-1".into()));
    assert!(pool.list().await.unwrap().is_empty());
    assert_eq!(probe.metadata(), [("request".to_owned(), Value::Str("r-1".into()))]);
}

#[utopia_async::test]
async fn test_direct_transaction_calls_reach_the_borrowed_adapter() {
    let probe = Arc::new(Probe::new("memory"));
    let pool = pool(&probe);
    assert!(pool.start_transaction().await.unwrap());
    assert!(probe.in_transaction());
    assert!(pool.commit_transaction().await.unwrap());
    assert!(!probe.in_transaction());
    assert!(
        !pool.commit_transaction().await.unwrap(),
        "A commit without a transaction reports false, as the adapter does"
    );
    assert!(pool.start_transaction().await.unwrap());
    assert!(pool.rollback_transaction().await.unwrap());
    assert!(!probe.in_transaction());
    assert!(!pool.rollback_transaction().await.unwrap());
}

// PoolHostnameTest

#[utopia_async::test]
async fn test_the_hostname_is_the_pooled_adapters_unless_the_pool_has_one() {
    let pool = pool(&Arc::new(Probe::new("x").hostname("db-1")));
    assert_eq!(pool.hostname().await.unwrap(), "db-1");
    pool.set_hostname("edge-1");
    assert_eq!(pool.hostname().await.unwrap(), "edge-1");
    pool.set_hostname("");
    assert_eq!(pool.hostname().await.unwrap(), "db-1");
}

#[utopia_async::test]
async fn test_a_read_write_pool_follows_the_hostname_set_after_it_answered() {
    let write = Arc::new(Probe::new("write").hostname("db-1"));
    let read = Arc::new(Probe::new("read").hostname("replica-1"));
    let pool: ReadWritePool<Backing> = Pool::read_write(connections(&write).0, connections(&read).0);
    assert_eq!(pool.hostname().await.unwrap(), "db-1");
    pool.set_hostname("edge-1");
    assert_eq!(pool.hostname().await.unwrap(), "edge-1");
    pool.set_hostname("");
    assert_eq!(pool.hostname().await.unwrap(), "db-1");
}

// PoolCapabilityTest (adapter level)

fn checkouts(probe: &Probe) -> usize {
    probe.checkouts.load(Ordering::SeqCst)
}

#[utopia_async::test]
async fn test_a_capability_question_on_a_cold_pool_checks_out_once() {
    let probe = Arc::new(Probe::new("memory"));
    let pool = pool(&probe);
    assert!(pool.supports(Capability::Operators));
    assert!(!pool.supports(Capability::AlterLock));
    assert_eq!(pool.capabilities(), utopia_database::adapter::memory::Memory::new().capabilities());
    assert_eq!(checkouts(&probe), 1);
}

/// MariaDB's `ST_AsBinary` of `POINT(x y)` with its SRID prefix.
fn mariadb_point(x: f64, y: f64) -> Vec<u8> {
    let mut wkb = 4326u32.to_le_bytes().to_vec();
    wkb.push(1);
    wkb.extend(1u32.to_le_bytes());
    wkb.extend(x.to_le_bytes());
    wkb.extend(y.to_le_bytes());
    wkb
}

/// A page of 1,000 rows with a point column: each value is decoded after the read.
fn decode_points(pool: &Pool<Backing>) -> Vec<Value> {
    (0..1000).map(|i| Spatial::decode(pool, &mariadb_point(f64::from(i), -1.5), ColumnType::Point).unwrap()).collect()
}

#[utopia_async::test]
async fn test_spatial_values_are_decoded_with_one_checkout_per_pool_not_one_per_value() {
    let probe = Arc::new(Probe::new("mariadb").spatial(Some(Geometry::MariaDb)));
    let cached = pool(&probe);
    let decoded = decode_points(&cached);
    assert_eq!(checkouts(&probe), 1);
    assert!(probe.calls().iter().all(|call| *call != "decode"), "{:?}", probe.calls());

    // The values a connection decodes, one checkout each, as before.
    let connection = Arc::new(Probe::new("mariadb").spatial(None));
    let per_value = pool(&connection);
    assert_eq!(decode_points(&per_value), decoded);
    assert_eq!(checkouts(&connection), 1000 + 1);
    assert_eq!(decoded[7], Value::Array([Value::Float(7.0), Value::Float(-1.5)].into_iter().collect()));
}

#[utopia_async::test]
async fn test_a_warmed_pool_decodes_spatial_values_with_no_checkout() {
    let probe = Arc::new(Probe::new("mariadb").spatial(Some(Geometry::MariaDb)));
    let warmed = pool(&probe);
    warmed.warm().await.unwrap();
    let before = checkouts(&probe);
    decode_points(&warmed);
    assert_eq!(checkouts(&probe), before);
}

#[utopia_async::test]
async fn test_every_handle_over_one_pool_shares_the_answers() {
    let probe = Arc::new(Probe::new("memory"));
    let (connections, down) = connections(&probe);
    assert!(handle(connections.clone()).supports(Capability::Operators));
    down.store(true, Ordering::SeqCst);
    let before = checkouts(&probe);
    let other = handle(connections);
    assert!(other.supports(Capability::Operators));
    assert!(other.supports(Capability::IndexFulltext));
    assert_eq!(checkouts(&probe), before);
}

#[utopia_async::test]
async fn test_features_are_asked_once_per_feature() {
    let probe = Arc::new(Probe::new("memory"));
    let (connections, down) = connections(&probe);
    let pool = handle(connections);
    assert!(pool.has_feature(Feature::Relationships));
    assert!(!pool.has_feature(Feature::Spatial));
    assert_eq!(checkouts(&probe), 2);
    down.store(true, Ordering::SeqCst);
    assert!(pool.has_feature(Feature::Relationships));
    assert!(!pool.has_feature(Feature::Spatial));
    assert_eq!(checkouts(&probe), 2);
}

#[utopia_async::test]
async fn test_defined_attributes_always_asks_a_connection_with_a_mode_of_its_own() {
    let probe = Arc::new(Probe::new("mongo").schemaless());
    let pool = pool(&probe);
    assert!(pool.has_feature(Feature::Schemaless));
    let before = checkouts(&probe);
    probe.set_own_schemaless(true);
    assert!(!pool.supports(Capability::DefinedAttributes));
    probe.set_own_schemaless(false);
    assert!(pool.supports(Capability::DefinedAttributes));
    assert_eq!(checkouts(&probe) - before, 2);
    assert!(
        probe.supports(Capability::DefinedAttributes),
        "A handle that never set the schema mode must leave the connection's own"
    );
}

#[utopia_async::test]
async fn test_defined_attributes_is_asked_once_per_mode_the_handle_set() {
    let probe = Arc::new(Probe::new("mongo").schemaless());
    let (connections, _) = connections(&probe);
    let pool = handle(connections.clone());
    pool.set_schemaless(true);
    let base = checkouts(&probe);
    assert!(!pool.supports(Capability::DefinedAttributes));
    assert!(!pool.supports(Capability::DefinedAttributes));
    // The first question also asks whether the connection has a schema mode.
    let asked = checkouts(&probe) - base;
    assert!(asked <= 2, "A schema mode the handle set is asked of a connection once");
    probe.set_own_schemaless(false);
    assert!(
        !pool.supports(Capability::DefinedAttributes),
        "Every connection the handle borrows is put in its mode first"
    );

    pool.set_schemaless(false);
    let base = checkouts(&probe);
    assert!(pool.supports(Capability::DefinedAttributes));
    assert!(pool.supports(Capability::DefinedAttributes));
    assert_eq!(checkouts(&probe) - base, 1, "Each mode is answered by a connection in that mode");

    let other = handle(connections);
    other.set_schemaless(true);
    let base = checkouts(&probe);
    assert!(!other.supports(Capability::DefinedAttributes));
    assert!(pool.supports(Capability::DefinedAttributes));
    assert_eq!(checkouts(&probe) - base, 0, "Handles over one pool share the answer of each mode");
}

#[utopia_async::test]
async fn test_setting_the_schema_mode_on_a_pool_of_schema_enforcing_adapters_leaves_them_enforcing_it() {
    let probe = Arc::new(Probe::new("memory"));
    let (connections, down) = connections(&probe);
    let pool = handle(connections);
    assert!(!pool.has_feature(Feature::Schemaless));
    down.store(true, Ordering::SeqCst);
    Schemaless::set_schemaless(&pool, true);
    Schemaless::set_schemaless(&pool, false);
    down.store(false, Ordering::SeqCst);
    Schemaless::set_schemaless(&pool, true);
    assert!(pool.supports(Capability::DefinedAttributes));
    assert!(!Schemaless::is_schemaless(&pool), "a pool of schema-enforcing adapters has no schemaless mode");
}

#[utopia_async::test]
async fn test_a_failed_first_checkout_answers_nothing_and_the_next_one_fills_the_answers() {
    let probe = Arc::new(Probe::new("memory"));
    let (connections, down) = connections(&probe);
    let pool = handle(connections);
    down.store(true, Ordering::SeqCst);
    assert!(
        !pool.supports(Capability::Operators),
        "A capability question with no answer yet has none while the backing is down"
    );
    down.store(false, Ordering::SeqCst);
    assert!(pool.supports(Capability::Operators));
    down.store(true, Ordering::SeqCst);
    assert!(pool.supports(Capability::Operators));
}

// FeatureContractTest, LimitsTest (pool parts)

#[utopia_async::test]
async fn test_memory_pool_has_feature_delegates_to_inner_adapter() {
    let pool = handle(
        connections_of("plain", 1, || Arc::new(utopia_database::adapter::memory::Memory::new()) as Arc<dyn Adapter>).0,
    );
    assert!(pool.has_feature(Feature::Relationships));
    assert!(!pool.has_feature(Feature::Upserts));
    assert!(pool.relationships().is_some());
    assert!(pool.upserts().is_none());
}

#[utopia_async::test]
async fn test_pool_answers_for_timeouts_without_a_connection() {
    let probe = Arc::new(Probe::new("x"));
    let (connections, down) = connections(&probe);
    down.store(true, Ordering::SeqCst);
    let pool = handle(connections);
    assert!(pool.has_feature(Feature::Timeouts));
    assert!(pool.timeouts().is_some());
    assert_eq!(checkouts(&probe), 0);
}

#[utopia_async::test]
async fn test_a_pool_answers_with_the_limits_of_the_adapter_it_borrows() {
    let probe = Arc::new(Probe::new("memory"));
    let pool = pool(&probe);
    assert_eq!(pool.limits().index_length, 1024);
    assert_eq!(pool.limits().id_type, utopia_query::schema::ColumnType::Integer);
    let asked = probe.calls().iter().filter(|c| **c == "limits").count();
    pool.set_shared_tables(true);
    pool.limits();
    assert_eq!(
        probe.calls().iter().filter(|c| **c == "limits").count(),
        asked + 1,
        "The pool asks again once shared tables change the limits"
    );
}

// PoolCoroutineTransactionTest, with tasks

#[utopia_async::test(threads = 4)]
async fn test_a_sibling_runs_outside_another_tasks_transaction() {
    let made = Arc::new(Mutex::new(Vec::<Arc<Probe>>::new()));
    let record = made.clone();
    let (connections, _) = connections_of("memory", 2, move || {
        let probe = Arc::new(Probe::new("memory"));
        record.lock().unwrap().push(probe.clone());
        probe as Arc<dyn Adapter>
    });
    let pool = Arc::new(handle(connections));
    let (entered_tx, entered_rx) = utopia_async::sync::oneshot::channel::<()>();
    let (release_tx, release_rx) = utopia_async::sync::oneshot::channel::<()>();

    let owner = {
        let pool = pool.clone();
        utopia_async::spawn(async move {
            let mut entered = Some(entered_tx);
            let mut release = Some(release_rx);
            with_transaction(&*pool, || {
                let pool = pool.clone();
                let entered = entered.take();
                let release = release.take();
                async move {
                    let inside = pool.in_transaction();
                    pool.ping().await?;
                    if let Some(entered) = entered {
                        let _ = entered.send(());
                    }
                    if let Some(release) = release {
                        let _ = release.await;
                    }
                    Ok(inside)
                }
            })
            .await
            .unwrap()
        })
    };
    entered_rx.await.unwrap();
    let sibling = {
        let pool = pool.clone();
        utopia_async::spawn(async move {
            let outside = pool.in_transaction();
            pool.ping().await.unwrap();
            let nested = with_transaction(&*pool, || async { Ok(pool.in_transaction()) }).await.unwrap();
            (outside, nested, utopia_async::task::id().expect("inside a task"))
        })
    };
    let (sibling_outside, sibling_nested, sibling_task) = sibling.await.unwrap();
    release_tx.send(()).unwrap();
    let owner_inside = owner.await.unwrap();

    assert!(owner_inside);
    assert!(!sibling_outside);
    assert!(sibling_nested);
    let pinned = made.lock().unwrap()[0].clone();
    assert!(
        !pinned.snapshots.lock().unwrap().iter().any(|s| s.task == Some(sibling_task)),
        "the sibling must not run on the pinned connection"
    );
    assert!(!pool.in_transaction());
}

#[utopia_async::test(threads = 4)]
async fn test_a_task_started_inside_a_transaction_runs_in_it() {
    let probe = Arc::new(Probe::new("memory"));
    let pool = Arc::new(pool(&probe));
    let child = with_transaction(&*pool, || {
        let pool = pool.clone();
        async move {
            let inner = pool.clone();
            Ok(utopia_async::spawn(inherit(async move { inner.in_transaction() })).await.unwrap())
        }
    })
    .await
    .unwrap();
    assert!(child);
    assert!(!pool.in_transaction());
}

#[utopia_async::test(threads = 4)]
async fn test_tasks_on_the_pinned_connection_keep_their_own_tenant() {
    let probe = Arc::new(Probe::new("memory"));
    let pool = Arc::new(pool(&probe));
    let tenant = pool.state().tenant();
    tenant
        .with(Value::Int(1), async {
            with_transaction(&*pool, || {
                let pool = pool.clone();
                let probe = probe.clone();
                async move {
                    let (paused_tx, paused_rx) = utopia_async::sync::oneshot::channel::<()>();
                    let (resume_tx, resume_rx) = utopia_async::sync::oneshot::channel::<()>();
                    let paused = Mutex::new(Some((paused_tx, resume_rx)));
                    probe.pause_next_ping(move || {
                        let (paused_tx, resume_rx) = paused.lock().unwrap().take().unwrap();
                        Box::pin(async move {
                            let _ = paused_tx.send(());
                            let _ = resume_rx.await;
                        })
                    });
                    let child = {
                        let pool = pool.clone();
                        utopia_async::spawn(inherit(async move {
                            pool.state().tenant().with(Value::Int(2), pool.ping()).await.unwrap();
                        }))
                    };
                    paused_rx.await.unwrap();
                    pool.ping().await?;
                    resume_tx.send(()).unwrap();
                    child.await.unwrap();
                    Ok(())
                }
            })
            .await
        })
        .await
        .unwrap();

    let pings: Vec<(Value, Value)> =
        probe.snapshots.lock().unwrap().iter().map(|s| (s.before.clone(), s.after.clone())).collect();
    assert_eq!(pings, [(Value::Int(1), Value::Int(1)), (Value::Int(2), Value::Int(2))]);
}

/// A pool with replicas takes its extra connection on both sides, each bounded by its own size:
/// a write that makes the reads sticky while a list runs sends them to a side whose leave is
/// already taken.
#[utopia_async::test]
async fn test_an_extra_connection_of_a_replicated_pool_is_taken_on_both_sides() {
    let (write, read) = (Arc::new(Probe::new("write")), Arc::new(Probe::new("read")));
    let made = write.clone();
    let write_side = connections_of("memory", 4, move || made.clone() as Arc<dyn Adapter>).0;
    let made = read.clone();
    let read_side = connections_of("memory", 24, move || made.clone() as Arc<dyn Adapter>).0;
    let pool = Pool::read_write(write_side.clone(), read_side.clone());
    pool.set_sticky(true).set_sticky_duration(5000);
    let quarter = |size: usize| size / 4;
    let lease = pool.extra_connection(quarter).unwrap();
    pool.create_collection("posts", &[], &[]).await.unwrap();
    assert!(write_side.extra(1).is_none(), "the write side of 4 lends one");
    assert!(pool.extra_connection(quarter).is_none());
    let held: Vec<_> = (0..5).map(|_| read_side.extra(6).unwrap()).collect();
    assert!(read_side.extra(6).is_none(), "the read side of 24 lends six");
    drop(lease);
    let sixth = read_side.extra(6).unwrap();
    assert!(pool.extra_connection(quarter).is_none());
    assert!(write_side.extra(1).is_some(), "a refused lease keeps nothing of the write side");
    drop((held, sixth));
    assert!(pool.extra_connection(quarter).is_some());
}

// ReadWritePoolTest (routing)

fn read_write() -> (ReadWritePool<Backing>, Arc<Probe>, Arc<Probe>) {
    let write = Arc::new(Probe::new("write"));
    let read = Arc::new(Probe::new("read"));
    let pool = Pool::read_write(connections(&write).0, connections(&read).0);
    (pool, write, read)
}

#[utopia_async::test]
async fn test_read_methods_route_to_the_read_pool() {
    let (pool, write, read) = read_write();
    let c = collection("posts");
    pool.find(&c, vec![], Find::default()).await.unwrap_err();
    pool.get_document(&c, "x", vec![], false).await.unwrap();
    pool.count(&c, vec![], None).await.unwrap_err();
    pool.sum(&c, "a", vec![], None).await.unwrap_err();
    pool.exists("db").await.unwrap();
    pool.collection_exists("db", "c").await.unwrap();
    pool.list().await.unwrap();
    pool.schema_attributes("c").await.unwrap();
    pool.schema_indexes("c").await.unwrap();
    pool.size_of_collection("c").await.unwrap();
    pool.size_of_collection_on_disk("c").await.unwrap();
    pool.ping().await.unwrap();
    Connection::id(&pool).await.unwrap();
    pool.capabilities();
    pool.limits();
    pool.has_feature(Feature::Spatial);
    pool.attribute_width(&c).unwrap();
    pool.count_of_attributes(&c).unwrap();
    pool.count_of_indexes(&c).unwrap();
    pool.column_type(&utopia_database::attribute::Attribute::string("a", 1)).unwrap();
    for call in [
        "find",
        "getDocument",
        "count",
        "sum",
        "exists",
        "collectionExists",
        "list",
        "getSchemaAttributes",
        "getSchemaIndexes",
        "getSizeOfCollection",
        "getSizeOfCollectionOnDisk",
        "ping",
        "id",
        "capabilities",
        "limits",
        "getAttributeWidth",
        "getCountOfAttributes",
        "getCountOfIndexes",
        "getColumnType",
    ] {
        assert!(read.calls().contains(&call), "{call} must reach the read pool");
    }
    assert!(write.calls().is_empty(), "no read reaches the write pool: {:?}", write.calls());
}

#[utopia_async::test]
async fn test_writes_route_to_the_write_pool_and_make_reads_sticky() {
    let (pool, write, read) = read_write();
    pool.set_sticky(true).set_sticky_duration(5000);
    pool.create_collection("posts", &[], &[]).await.unwrap();
    assert_eq!(write.calls(), ["createCollection"]);
    pool.ping().await.unwrap();
    assert!(write.calls().contains(&"ping"), "a read right after a write stays on the write pool");
    assert!(read.calls().is_empty());
    assert!(!pool.served_by_replica());
}

#[utopia_async::test]
async fn test_the_first_cast_leaves_the_reads_on_the_read_pool() {
    let (pool, write, read) = read_write();
    pool.set_sticky(true).set_sticky_duration(5000);
    Casting::cast_datetime(&pool, "2026-01-01 00:00:00").unwrap_err();
    pool.ping().await.unwrap();
    assert!(read.calls().contains(&"ping"));
    assert_eq!(checkouts(&write), 0, "a cast is no write");
}

#[utopia_async::test]
async fn test_sticky_duration_expiry_and_disabled_stickiness_route_reads_normally() {
    let (pool, write, read) = read_write();
    pool.set_sticky_duration(1);
    pool.create_collection("posts", &[], &[]).await.unwrap();
    utopia_async::sleep(Duration::from_millis(5)).await;
    pool.ping().await.unwrap();
    assert!(read.calls().contains(&"ping"));
    assert!(pool.served_by_replica());

    let (pool, write2, read2) = read_write();
    pool.set_sticky(false);
    pool.create_collection("posts", &[], &[]).await.unwrap();
    pool.ping().await.unwrap();
    assert!(read2.calls().contains(&"ping"));
    assert!(!write2.calls().contains(&"ping"));
    let _ = write;
}

#[utopia_async::test]
async fn test_reads_that_decide_a_write_and_reads_after_a_transaction_go_to_the_primary() {
    let (pool, write, read) = read_write();
    let c = collection("posts");
    pool.set_sticky(false);
    pool.get_document(&c, "x", vec![], true).await.unwrap();
    pool.find(&c, vec![], Find { for_permission: utopia_database::PermissionType::Update, ..Find::default() })
        .await
        .unwrap_err();
    assert_eq!(write.calls(), ["getDocument", "find"]);
    assert!(read.calls().is_empty());

    let (pool, write, read) = read_write();
    write.memory().create_collection("posts", &[], &[]).await.unwrap();
    with_transaction(&pool, || async { pool.get_document(&c, "x", vec![], false).await }).await.unwrap();
    pool.get_document(&c, "x", vec![], false).await.unwrap();
    assert!(
        read.calls().is_empty(),
        "reads inside and right after a transaction stay on the primary: {:?}",
        read.calls()
    );
}

/// PHP: `ReadWritePoolWriteDecisionTest::testALockingFindReadsThePrimary`.
#[utopia_async::test]
async fn test_a_locking_find_reads_the_primary() {
    let (pool, write, read) = read_write();
    pool.set_sticky(false);
    let sessions = collection("sessions");
    for (probe, expiry) in [(&write, "2099"), (&read, "2025")] {
        probe.memory().create_collection("sessions", &[], &[]).await.unwrap();
        let mut session = Array::new();
        session.set(ArrayKey::from("$id"), Value::Str(Str::from("session")));
        session.set(ArrayKey::from("expiry"), Value::Str(Str::from(expiry)));
        probe.memory().create_document(&sessions, Document::new(session).unwrap()).await.unwrap();
    }
    write.clear_calls();
    read.clear_calls();

    let options = Find { for_update: true, ..Find::default() };
    let documents = pool.authorization().skip(pool.find(&sessions, vec![], options)).await.unwrap();

    assert_eq!(documents.len(), 1, "The locking find should return the session");
    assert_eq!(
        documents[0].get("expiry").map(utopia_database::value::to_text).as_deref(),
        Some("2099"),
        "The locking find was routed to a replica that has not seen the renewal"
    );
    assert_eq!(write.calls(), ["find"]);
    assert!(read.calls().is_empty(), "a locking find never reaches the replica: {:?}", read.calls());
}

#[utopia_async::test]
async fn test_the_read_replica_receives_the_write_hooks_and_clears_a_stale_timeout() {
    let write = Arc::new(Probe::new("write"));
    let read = Arc::new(Probe::new("read").timeouts());
    read.set_timeout(99, Event::All).unwrap();
    let pool: ReadWritePool<Backing> = Pool::read_write(connections(&write).0, connections(&read).0);
    let hook: Arc<dyn Write> = Arc::new(NoHook);
    pool.add_write_hook(hook.clone());
    pool.set_sticky(false);
    pool.ping().await.unwrap();
    assert_eq!(hook_ptrs(&read.write_hooks()), hook_ptrs(&[hook]));
    assert!(read.recorded_timeouts().is_empty());
}

// A pool emptied by a burst must not freeze the runtime

type Channel = utopia_pools::Pool<Pooled, utopia_pools::Channel<Pooled>>;

/// A pool of one `probe` connection whose checkouts wait up to 10 s for a
/// free connection, as the API's database pools do.
fn waiting_pool(probe: &Arc<Probe>) -> Channel {
    let probe = probe.clone();
    utopia_pools::Pool::new(
        utopia_pools::Channel::new(),
        "waiting",
        1,
        move || {
            let probe = probe.clone();
            async move { Ok::<_, utopia_database::Error>(Pooled(probe as Arc<dyn Adapter>)) }
        },
        10.0,
    )
    .unwrap()
}

/// Runs `test` on a runtime of one worker and one blocking thread, and fails
/// when it has not ended after 10 s: a runtime whose every thread waits for a
/// connection runs nothing, its timers included, so it never ends.
fn without_freezing<F: std::future::Future<Output = ()> + Send + 'static>(test: impl FnOnce() -> F + Send + 'static) {
    let (done, ended) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = utopia_async::Builder::multi_thread().threads(1).blocking_threads(1).build().unwrap();
        runtime.block_on(test());
        let _ = done.send(());
    });
    ended.recv_timeout(Duration::from_secs(10)).expect("the runtime froze: every thread waits for a connection");
}

/// Holds the pool's only connection in a transaction until `release` fires;
/// `entered` fires once it holds it.
fn hold(
    connections: &Channel,
    entered: utopia_async::sync::oneshot::Sender<()>,
    release: utopia_async::sync::oneshot::Receiver<()>,
) -> utopia_async::JoinHandle<()> {
    let pool = Arc::new(Pool::new(connections.clone()));
    utopia_async::spawn(async move {
        let mut entered = Some(entered);
        let mut release = Some(release);
        with_transaction(&*pool, || {
            let (entered, release) = (entered.take(), release.take());
            async move {
                if let Some(entered) = entered {
                    let _ = entered.send(());
                }
                if let Some(release) = release {
                    let _ = release.await;
                }
                Ok(())
            }
        })
        .await
        .unwrap();
    })
}

/// Each request builds a handle over the shared pool and its database asks
/// the handle's limits (`Database::profile()`). Asking a connection for
/// them parked a thread per request until one came back: once a burst had
/// every connection out, the requests waiting took every thread, and the
/// tasks holding the connections never ran again to hand them back (the
/// tor1 freeze of 2026-12-06). The limits are the pool's, answered once.
#[test]
fn test_a_new_handle_answers_its_limits_while_every_connection_is_out() {
    without_freezing(|| async {
        let probe = Arc::new(Probe::new("memory"));
        let connections = waiting_pool(&probe);
        Pool::new(connections.clone()).warm().await.unwrap();
        let (entered_tx, entered_rx) = utopia_async::sync::oneshot::channel();
        let (release_tx, release_rx) = utopia_async::sync::oneshot::channel();
        let holder = hold(&connections, entered_tx, release_rx);
        entered_rx.await.unwrap();

        let checked_out = checkouts(&probe);
        let requests: Vec<_> = (0..4)
            .map(|_| {
                let connections = connections.clone();
                utopia_async::spawn(async move {
                    let shared = Pool::new(connections.clone());
                    shared.set_shared_tables(true);
                    (Pool::new(connections).limits().index_length, shared.limits().index_length)
                })
            })
            .collect();
        for request in requests {
            assert_eq!(request.await.unwrap(), (1024, 1024));
        }
        assert_eq!(checkouts(&probe), checked_out, "the limits were asked of a connection");
        release_tx.send(()).unwrap();
        holder.await.unwrap();
    });
}

/// The answers that hang on the engine alone come from the connection a handle last checked
/// out, so attribute creation and transaction retries keep working while every connection is out.
#[test]
fn test_engine_answers_need_no_connection_once_a_handle_checked_one_out() {
    type Answers = (bool, i64, i64, i64, utopia_query::schema::IndexType, Option<String>);
    fn answers(pool: &Pool<utopia_pools::Channel<Pooled>>) -> Answers {
        let failure = utopia_database::Error::new(Kind::Transaction, "deadlock");
        let collection = collection("c");
        (
            pool.is_retryable(&failure),
            pool.attribute_width(&collection).unwrap(),
            pool.count_of_attributes(&collection).unwrap(),
            pool.count_of_indexes(&collection).unwrap(),
            pool.schema_index_type(utopia_query::schema::IndexType::Fulltext),
            pool.column_type(&utopia_database::Attribute::string("name", 64)).unwrap(),
        )
    }

    without_freezing(|| async {
        let probe = Arc::new(Probe::new("memory"));
        let connections = waiting_pool(&probe);
        let handle = Arc::new(Pool::new(connections.clone()));
        handle.warm().await.unwrap();
        let expected = answers(&handle);
        let (entered_tx, entered_rx) = utopia_async::sync::oneshot::channel();
        let (release_tx, release_rx) = utopia_async::sync::oneshot::channel();
        let holder = hold(&connections, entered_tx, release_rx);
        entered_rx.await.unwrap();

        let checked_out = checkouts(&probe);
        let calls: Vec<_> = (0..4)
            .map(|_| {
                let handle = handle.clone();
                utopia_async::spawn(async move { answers(&handle) })
            })
            .collect();
        for call in calls {
            assert_eq!(call.await.unwrap(), expected);
        }
        assert_eq!(checkouts(&probe), checked_out, "an engine answer was asked of a connection");
        release_tx.send(()).unwrap();
        holder.await.unwrap();
    });
}

/// A handle that never set the schema mode keeps the connections' own while every connection is
/// out, instead of taking the pool for one without defined attributes.
#[test]
fn test_the_schema_mode_of_the_connections_is_known_while_every_connection_is_out() {
    without_freezing(|| async {
        for schemaless in [false, true] {
            let probe = Arc::new(Probe::new("mongo").schemaless());
            probe.set_own_schemaless(schemaless);
            let connections = waiting_pool(&probe);
            Pool::new(connections.clone()).warm().await.unwrap();
            let (entered_tx, entered_rx) = utopia_async::sync::oneshot::channel();
            let (release_tx, release_rx) = utopia_async::sync::oneshot::channel();
            let holder = hold(&connections, entered_tx, release_rx);
            entered_rx.await.unwrap();

            assert_eq!(Pool::new(connections).supports(Capability::DefinedAttributes), !schemaless);
            release_tx.send(()).unwrap();
            holder.await.unwrap();
        }
    });
}

/// A synchronous call that does need a connection while every one is out
/// waits for one in place on one thread at most: the others take one only
/// when it is free at once, so the runtime keeps a thread to run the task
/// that hands the connection back.
#[test]
fn test_synchronous_calls_waiting_for_a_connection_leave_the_runtime_running() {
    without_freezing(|| async {
        let probe = Arc::new(Probe::new("memory"));
        let connections = waiting_pool(&probe);
        let (entered_tx, entered_rx) = utopia_async::sync::oneshot::channel();
        let (release_tx, release_rx) = utopia_async::sync::oneshot::channel();
        let holder = hold(&connections, entered_tx, release_rx);
        entered_rx.await.unwrap();

        let calls: Vec<_> = (0..4)
            .map(|_| {
                let connections = connections.clone();
                utopia_async::spawn(async move {
                    let failure = utopia_database::Error::new(Kind::Database, "deadlock");
                    Pool::new(connections).is_retryable(&failure)
                })
            })
            .collect();
        utopia_async::sleep(Duration::from_millis(100)).await;
        release_tx.send(()).unwrap();
        holder.await.unwrap();
        for call in calls {
            call.await.unwrap();
        }
        assert_eq!(connections.count(), 1, "a connection was not handed back");
    });
}

// Lanes (not in PHP)

/// A pool of `size` `probe` connections whose checkouts wait up to 10 s for a free one, as the
/// API's database pools do.
fn lane_pool(probe: &Arc<Probe>, size: usize) -> Channel {
    let probe = probe.clone();
    utopia_pools::Pool::new(
        utopia_pools::Channel::new(),
        "lane",
        size,
        move || {
            let probe = probe.clone();
            async move { Ok::<_, utopia_database::Error>(Pooled(probe as Arc<dyn Adapter>)) }
        },
        10.0,
    )
    .unwrap()
}

/// Starts `lists` finds and counts on handles over `connections` (with `lane`, when given), each
/// answering with whether it was shed and how long it took.
fn slow_lists(
    connections: &Channel,
    lane: Option<&Lane>,
    lists: usize,
) -> Vec<utopia_async::JoinHandle<(bool, Duration)>> {
    (0..lists)
        .map(|i| {
            let handle = Pool::new(connections.clone());
            let handle = match lane {
                Some(lane) => handle.with_lane(lane.clone()),
                None => handle,
            };
            utopia_async::spawn(async move {
                let started = std::time::Instant::now();
                let result = if i % 2 == 0 {
                    handle.find(&collection("rows"), vec![], Find::default()).await.map(|_| ())
                } else {
                    handle.count(&collection("rows"), vec![], None).await.map(|_| ())
                };
                (result.is_err_and(|e| Lane::is_shed(&e)), started.elapsed())
            })
        })
        .collect()
}

/// How long `reads` documents read by id one after the other take on handles over `connections`.
async fn point_reads(connections: &Channel, lane: Option<&Lane>, reads: usize) -> Duration {
    let started = std::time::Instant::now();
    for _ in 0..reads {
        let handle = Pool::new(connections.clone());
        let handle = match lane {
            Some(lane) => handle.with_lane(lane.clone()),
            None => handle,
        };
        let _ = handle.get_document(&collection("users"), "u1", vec![], false).await;
    }
    started.elapsed()
}

/// The nyc3 shadow of 2026-12-08: slow lists took every connection of a pool, and reads of a
/// document by id waited seconds for one. Without a lane, a read by id behind four 1 s lists
/// on a pool of four waits for the first of them to end.
#[utopia_async::test]
async fn test_without_a_lane_slow_lists_starve_point_reads() {
    let probe = Arc::new(Probe::new("memory"));
    probe.slow_reads(Duration::from_millis(1000));
    let connections = lane_pool(&probe, 4);
    let lists = slow_lists(&connections, None, 4);
    utopia_async::sleep(Duration::from_millis(50)).await;

    let waited = point_reads(&connections, None, 1).await;
    assert!(waited >= Duration::from_millis(800), "the read by id got a connection in {waited:?}");
    for list in lists {
        assert!(!list.await.unwrap().0);
    }
}

/// With a lane of half the pool, the lists hold two connections: the four past them are shed
/// after the lane's wait, reported to `on_shed`, and every read by id gets one of the other
/// connections at once. The slots come back with the lists.
#[utopia_async::test]
async fn test_slow_lists_hold_only_their_lanes_slots_and_point_reads_keep_the_rest() {
    let probe = Arc::new(Probe::new("memory"));
    probe.slow_reads(Duration::from_millis(1000));
    let connections = lane_pool(&probe, 4);
    let shed = Arc::new(Mutex::new(Vec::new()));
    let lane = Lane::new(2, Duration::from_millis(100)).on_shed({
        let shed = shed.clone();
        move |method| shed.lock().unwrap().push(method)
    });
    let lists = slow_lists(&connections, Some(&lane), 6);
    utopia_async::sleep(Duration::from_millis(50)).await;
    assert_eq!(lane.free(), 0);

    let waited = point_reads(&connections, Some(&lane), 8).await;
    assert!(waited < Duration::from_millis(300), "8 reads by id took {waited:?}");

    let mut outcomes = Vec::new();
    for list in lists {
        outcomes.push(list.await.unwrap());
    }
    let (shed_lists, ran): (Vec<_>, Vec<_>) = outcomes.into_iter().partition(|(shed, _)| *shed);
    assert_eq!(ran.len(), 2);
    assert_eq!(shed_lists.len(), 4);
    for (_, took) in &shed_lists {
        assert!(*took >= Duration::from_millis(100) && *took < Duration::from_millis(500), "shed after {took:?}");
    }
    let mut methods = shed.lock().unwrap().clone();
    methods.sort();
    assert_eq!(methods, ["count", "count", "find", "find"]);
    assert_eq!(lane.free(), 2);
}

/// A list dropped while it runs (the shadow request it served was cancelled) gives its slot back.
#[utopia_async::test]
async fn test_a_dropped_list_gives_its_lane_slot_back() {
    let probe = Arc::new(Probe::new("memory"));
    probe.slow_reads(Duration::from_secs(10));
    let connections = lane_pool(&probe, 2);
    let lane = Lane::new(1, Duration::from_millis(50));
    let list = slow_lists(&connections, Some(&lane), 1).remove(0);
    utopia_async::sleep(Duration::from_millis(50)).await;
    assert_eq!(lane.free(), 0);

    list.abort();
    let _ = list.await;
    assert_eq!(lane.free(), 1);
}

/// A list inside a transaction runs on the pinned connection and takes no slot: it is not shed
/// while the lane is full.
#[utopia_async::test]
async fn test_a_list_inside_a_transaction_takes_no_lane_slot() {
    let probe = Arc::new(Probe::new("memory"));
    let connections = lane_pool(&probe, 2);
    let lane = Lane::new(1, Duration::from_millis(10));
    // Fill the lane with a list that does not end during the test.
    probe.slow_reads(Duration::from_secs(10));
    let list = slow_lists(&connections, Some(&lane), 1).remove(0);
    utopia_async::sleep(Duration::from_millis(50)).await;
    assert_eq!(lane.free(), 0);
    probe.slow_reads(Duration::ZERO);

    let pool = Pool::new(connections.clone()).with_lane(lane.clone());
    let pinned = with_transaction(&pool, || async {
        pool.find(&collection("rows"), vec![], Find::default())
            .await
            .map(|_| ())
            .or_else(|e| if Lane::is_shed(&e) { Err(e) } else { Ok(()) })
    })
    .await;
    assert!(pinned.is_ok(), "{pinned:?}");
    let outside = pool.find(&collection("rows"), vec![], Find::default()).await;
    assert!(outside.is_err_and(|e| Lane::is_shed(&e)));
    list.abort();
}

/// A pool lends what it has idle or has yet to open, none inside a transaction (whose calls
/// share the pinned connection), and a single adapter answers that it is no pool.
#[utopia_async::test]
async fn test_spare_connections_are_those_a_read_could_have_at_once() {
    let probe = Arc::new(Probe::new("memory"));
    let made = probe.clone();
    let (connections, _) = connections_of("memory", 2, move || made.clone() as Arc<dyn Adapter>);
    let pool = handle(connections.clone());
    let spare =
        |free| Some(Spare { free, size: 2, waiting: 0, longest_wait: Duration::ZERO, pool: connections.identity() });
    assert_eq!(pool.spare_connections(), spare(2));
    let lent = connections.pop().await.unwrap();
    assert_eq!(pool.spare_connections(), spare(1));
    connections.reclaim(&lent);
    assert_eq!(pool.spare_connections(), spare(2));
    let inside = with_transaction(&pool, || async { Ok(pool.spare_connections()) }).await.unwrap();
    assert_eq!(inside, spare(0));
    assert_eq!(probe.spare_connections(), None);
}

/// A pool counts the callers waiting for a connection to be handed back, and how long the
/// longest of them has waited; another pool's waiters are not its own.
#[utopia_async::test]
async fn test_spare_connections_count_the_callers_waiting() {
    let probe = Arc::new(Probe::new("memory"));
    let of = |name: &str| {
        let made = probe.clone();
        let connections = utopia_pools::Pool::new(
            utopia_pools::Channel::new(),
            name,
            1,
            move || {
                let adapter = made.clone() as Arc<dyn Adapter>;
                async move { Ok::<_, utopia_database::Error>(Pooled(adapter)) }
            },
            5.0,
        )
        .unwrap();
        (Pool::new(connections.clone()), connections)
    };
    let (pool, connections) = of("memory");
    let (other, _) = of("other");
    let lent = connections.pop().await.unwrap();
    assert_eq!(
        pool.spare_connections(),
        Some(Spare { free: 0, size: 1, waiting: 0, longest_wait: Duration::ZERO, pool: connections.identity() })
    );
    let waiter = utopia_async::spawn({
        let connections = connections.clone();
        async move { connections.pop().await.map(|connection| connections.reclaim(&connection).count()) }
    });
    while pool.spare_connections().is_some_and(|spare| spare.waiting == 0) {
        utopia_async::yield_now().await;
    }
    utopia_async::sleep(Duration::from_millis(20)).await;
    let spare = pool.spare_connections().unwrap();
    assert_eq!((spare.free, spare.waiting), (0, 1));
    assert!(spare.longest_wait >= Duration::from_millis(20), "{spare:?}");
    let idle = other.spare_connections().unwrap();
    assert_eq!((idle.free, idle.waiting, idle.longest_wait), (1, 0, Duration::ZERO));
    assert_ne!(idle.pool, spare.pool);
    assert_eq!(Pool::new(connections.clone()).spare_connections().map(|again| again.pool), Some(spare.pool));
    connections.reclaim(&lent);
    assert_eq!(waiter.await.unwrap().unwrap(), 1);
    assert_eq!(
        pool.spare_connections(),
        Some(Spare { free: 1, size: 1, waiting: 0, longest_wait: Duration::ZERO, pool: connections.identity() })
    );
}

/// Handles over one pool share its extra connections: at most `most` at once, each given back
/// when dropped. None inside a transaction, nor from an adapter that is no pool.
#[utopia_async::test]
async fn test_extra_connections_are_bounded_per_pool() {
    let probe = Arc::new(Probe::new("memory"));
    let made = probe.clone();
    let (connections, _) = connections_of("memory", 4, move || made.clone() as Arc<dyn Adapter>);
    let (one, other) = (handle(connections.clone()), handle(connections.clone()));
    let first = one.extra_connection(|_| 2).unwrap();
    let second = other.extra_connection(|_| 2).unwrap();
    assert!(one.extra_connection(|_| 2).is_none());
    drop(first);
    assert!(other.extra_connection(|_| 2).is_some());
    drop(second);
    let inside = with_transaction(&one, || async { Ok(one.extra_connection(|_| 2).is_none()) }).await.unwrap();
    assert!(inside);
    assert!(probe.extra_connection(|_| 2).is_none());
    assert_eq!(
        one.spare_connections(),
        Some(Spare { free: 4, size: 4, waiting: 0, longest_wait: Duration::ZERO, pool: connections.identity() })
    );
}

#[utopia_async::test]
async fn test_a_handle_joining_another_runs_on_its_pinned_connection_in_its_own_settings() {
    let probe = Arc::new(Probe::new("memory"));
    let probed = probe.clone();
    let (connections, _) = connections_of("memory", 1, move || probed.clone() as Arc<dyn Adapter>);
    let request = handle(connections.clone());
    request.set_namespace("_1");
    let platform = handle(connections.clone());
    platform.set_namespace("_console");
    let elsewhere = handle(connections_of("other", 1, || Arc::new(Probe::new("memory")) as Arc<dyn Adapter>).0);

    with_transaction(&request, || async {
        // The pool's only connection is the transaction's: a checkout of its own would fail.
        assert!(platform.list().await.is_err());
        platform
            .joining(&request, async {
                platform.list().await?;
                assert_eq!(probe.namespace(), "_console");
                Ok::<_, utopia_database::Error>(())
            })
            .await?;
        request.list().await?;
        assert_eq!(probe.namespace(), "_1");
        // A handle over another pool has nothing to join and checks out its own connection.
        elsewhere.joining(&request, elsewhere.list()).await?;
        Ok(())
    })
    .await
    .unwrap();
}
