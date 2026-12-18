//! Reads that miss the same cache slot at the same time make one database read: the others wait
//! for its fill and answer from the cache. A fill that fails leaves each of them to the database,
//! and nothing of the failure is cached.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use super::s;
use crate::attribute::Attribute;
use crate::cache::testing::Leasable;
use crate::database::Database;
use crate::database::spy::{Spy, Stage};
use crate::database::testing::block_on;
use crate::database::testing_memory::{collection, crud, doc, unique};
use crate::error::Error;
use crate::validator::authorization::Authorization;

const MOVIES: &str = "movies";

/// Reads at once.
const READS: usize = 8;

/// What a document read takes.
const LATENCY: Duration = Duration::from_millis(50);

/// A database over a spy with a cache that keeps versions, `movies` with `m1` stored and
/// nothing of it cached; the spy delaying reads, and failing the first read of a movie when
/// `fail` is set; how many movies the database read.
async fn movies(name: &str, fail: bool) -> (Database, Arc<Spy>, Arc<AtomicUsize>) {
    let spy = Spy::memory();
    let db = Database::new(spy.clone(), Arc::new(utopia_cache::Cache::from_dyn(Leasable::new())));
    db.set_authorization(Arc::new(Authorization::new(true)));
    db.authorization().add_role("any");
    db.set_database(name).set_namespace(&format!("{name}_{}", unique()));
    db.create(None).await.unwrap();
    collection(&db, MOVIES, vec![Attribute::string("name", 64)], crud(), false).await;
    db.create_document(MOVIES, doc(vec![("$id", s("m1")), ("name", s("Alien"))])).await.unwrap();
    let reads = Arc::new(AtomicUsize::new(0));
    let (counted, failed) = (reads.clone(), AtomicBool::new(!fail));
    spy.intercept(move |seen| {
        if seen.method == "getDocument" && seen.name == Some(MOVIES) && seen.stage == Stage::Before {
            counted.fetch_add(1, Ordering::SeqCst);
            if !failed.swap(true, Ordering::SeqCst) {
                return Err(Error::database("lost"));
            }
        }
        Ok(())
    });
    spy.delay(LATENCY);
    (db, spy, reads)
}

/// `READS` reads of `id` at once: what each answered.
async fn burst(db: &Database, id: &str) -> Vec<crate::error::Result<crate::document::Document>> {
    futures_util::future::join_all((0..READS).map(|_| db.get_document(MOVIES, id, Vec::new(), false))).await
}

#[test]
fn reads_missing_the_same_slot_at_once_make_one_database_read() {
    let _filters = crate::database::fixtures::stable_filters();
    block_on(async {
        let (db, _spy, reads) = movies("fills-one", false).await;
        let started = std::time::Instant::now();
        let read = burst(&db, "m1").await;
        let took = started.elapsed();
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        for document in read {
            let document = document.unwrap();
            assert_eq!((document.id(), document.get("name")), ("m1", Some(&s("Alien"))));
        }
        assert!(took < LATENCY * 2, "{took:?}");
    });
}

#[test]
fn reads_missing_a_document_that_does_not_exist_make_one_database_read() {
    let _filters = crate::database::fixtures::stable_filters();
    block_on(async {
        let (db, _spy, reads) = movies("fills-none", false).await;
        for document in burst(&db, "m2").await {
            assert!(document.unwrap().is_empty());
        }
        assert_eq!(reads.load(Ordering::SeqCst), 1);
    });
}

#[test]
fn reads_of_different_documents_do_not_wait_for_each_other() {
    let _filters = crate::database::fixtures::stable_filters();
    block_on(async {
        let (db, _spy, reads) = movies("fills-apart", false).await;
        db.create_document(MOVIES, doc(vec![("$id", s("m2")), ("name", s("Heat"))])).await.unwrap();
        reads.store(0, Ordering::SeqCst);
        let started = std::time::Instant::now();
        let (a, b) = futures_util::future::join(
            db.get_document(MOVIES, "m1", Vec::new(), false),
            db.get_document(MOVIES, "m2", Vec::new(), false),
        )
        .await;
        assert!(started.elapsed() < LATENCY * 2);
        assert_eq!((a.unwrap().id(), b.unwrap().id()), ("m1", "m2"));
        assert_eq!(reads.load(Ordering::SeqCst), 2);
    });
}

#[test]
fn a_failed_fill_leaves_each_waiting_read_to_the_database_and_caches_nothing() {
    let _filters = crate::database::fixtures::stable_filters();
    block_on(async {
        let (db, _spy, reads) = movies("fills-failed", true).await;
        let read = burst(&db, "m1").await;
        let errors: Vec<_> = read.iter().filter_map(|r| r.as_ref().err()).collect();
        assert_eq!(errors.len(), 1, "only the read that failed fails");
        assert_eq!(errors[0].message(), "lost");
        for document in read.iter().filter_map(|r| r.as_ref().ok()) {
            assert_eq!(document.id(), "m1");
        }
        // The waiting reads read the database themselves.
        assert_eq!(reads.load(Ordering::SeqCst), READS);
        // Nothing of the failure was kept.
        assert_eq!(db.get_document(MOVIES, "m1", Vec::new(), false).await.unwrap().id(), "m1");
    });
}

/// Reads `movies`/`m1` again from its own `DocumentRead` event, once.
struct Reread {
    db: std::sync::Mutex<Option<Database>>,
    done: AtomicBool,
}

#[async_trait::async_trait]
impl crate::hook::Lifecycle for Reread {
    async fn handle(&self, event: &crate::event::Domain) -> crate::error::Result<()> {
        if let crate::event::Domain::DocumentRead { document, .. } = event
            && document.id() == "m1"
            && !self.done.swap(true, Ordering::SeqCst)
        {
            let db = self.db.lock().unwrap().clone().unwrap();
            assert_eq!(db.get_document(MOVIES, "m1", Vec::new(), false).await?.id(), "m1");
        }
        Ok(())
    }
}

#[test]
fn a_read_hook_reading_the_same_document_does_not_wait_on_the_fill_when_the_save_failed() {
    let _filters = crate::database::fixtures::stable_filters();
    block_on(async {
        let cache = Leasable::new();
        let db = Database::new(
            Arc::new(crate::adapter::memory::Memory::new()),
            Arc::new(utopia_cache::Cache::from_dyn(cache.clone())),
        );
        db.set_authorization(Arc::new(Authorization::new(true)));
        db.authorization().add_role("any");
        db.set_database("fills-reentrant").set_namespace(&format!("fills_reentrant_{}", unique()));
        db.create(None).await.unwrap();
        collection(&db, MOVIES, vec![Attribute::string("name", 64)], crud(), false).await;
        db.create_document(MOVIES, doc(vec![("$id", s("m1")), ("name", s("Alien"))])).await.unwrap();
        cache.on_save(|_, _, _| Some(Err(utopia_cache::Error::Runtime("Cache unavailable".into()))));
        let reread = Arc::new(Reread { db: std::sync::Mutex::new(Some(db.clone())), done: AtomicBool::new(false) });
        db.add_hook(crate::database::Hook::lifecycle(reread.clone())).unwrap();

        let started = std::time::Instant::now();
        assert_eq!(db.get_document(MOVIES, "m1", Vec::new(), false).await.unwrap().id(), "m1");

        assert!(reread.done.load(Ordering::SeqCst), "the hook read the document again");
        assert!(started.elapsed() < Duration::from_secs(1), "{:?}", started.elapsed());
    });
}

/// A follower must finish while the leader's refused save is still held open.
#[test]
fn a_reader_during_lease_grace_does_not_wait_for_a_fill() {
    let _filters = crate::database::fixtures::stable_filters();
    block_on(async {
        use utopia_async::sync::oneshot;
        let (db, spy, reads) = movies("fills-grace", false).await;
        spy.delay(Duration::ZERO);
        let (adapter, cache) = crate::cache::testing::leasable();
        db.set_cache(cache.clone());
        db.get_collection(MOVIES).await.unwrap();
        let (_, key, field) = db.cache_keys(MOVIES, Some("m1"), &[]).await.unwrap();
        adapter.set_lease_grace_window(10000);
        cache.purge(&key, "").await.unwrap();

        let (entered, waiting) = oneshot::channel();
        let (release, held) = oneshot::channel();
        adapter.before_next_save(":movies:m1", async move {
            entered.send(()).unwrap();
            held.await.unwrap();
        });
        let read = || db.get_document(MOVIES, "m1", Vec::new(), false);
        let follower = async {
            waiting.await.unwrap();
            let document = read().await.unwrap();
            release.send(()).unwrap();
            document
        };
        let (first, second) =
            utopia_async::timeout(Duration::from_secs(2), futures_util::future::join(read(), follower))
                .await
                .expect("the follower waited for a save Redis will refuse");
        assert_eq!(first.unwrap().id(), "m1");
        assert_eq!(second.id(), "m1");
        assert_eq!(reads.load(Ordering::SeqCst), 2);
        assert!(cache.load(&key, 60, &field).await.unwrap().is_none());
        adapter.expire_tombstones();
        for result in burst(&db, "m1").await {
            assert_eq!(result.unwrap().id(), "m1");
        }
        assert_eq!(reads.load(Ordering::SeqCst), 3);
    });
}
