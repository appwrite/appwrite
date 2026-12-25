//! Reads that miss the same cache slot at the same time make one database read: the others wait
//! for its fill and answer from the cache. A fill that fails leaves them to the database, which
//! they read together, and nothing of the failure is cached. Reads of a collection whose cache is
//! blocked have no slot to fill, and share their database reads too.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use super::s;
use crate::attribute::Attribute;
use crate::cache::testing::Leasable;
use crate::database::Database;
use crate::database::fixtures::stable_filters;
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
    let _filters = stable_filters();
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
    let _filters = stable_filters();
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
    let _filters = stable_filters();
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
fn a_failed_fill_leaves_the_waiting_reads_to_the_database_and_caches_nothing() {
    let _filters = stable_filters();
    block_on(async {
        let (db, _spy, reads) = movies("fills-failed", true).await;
        let read = burst(&db, "m1").await;
        let errors: Vec<_> = read.iter().filter_map(|r| r.as_ref().err()).collect();
        assert_eq!(errors.len(), 1, "only the read that failed fails");
        assert_eq!(errors[0].message(), "lost");
        for document in read.iter().filter_map(|r| r.as_ref().ok()) {
            assert_eq!(document.id(), "m1");
        }
        // The failed read, the first of the waiting reads, and one for all that came after it.
        assert_eq!(reads.load(Ordering::SeqCst), 3);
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
    let _filters = stable_filters();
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

/// Blocks `movies`' cache as a writer that never finished leaves it.
async fn block(db: &Database) {
    let (collection_key, _) = db.cache_base_keys(MOVIES, None).await.unwrap();
    let token = crate::database::documents::cached::create_document_cache_token();
    crate::cache::Mutation::new(db.cache()).begin(&collection_key, &token, 600).await.unwrap();
    db.purge_cached_document(crate::database::METADATA, MOVIES).await.unwrap();
    db.get_collection(MOVIES).await.unwrap();
}

/// The first read starts at once; the others arrive while it runs, so one more answers them all.
#[test]
fn reads_of_a_blocked_collection_share_their_database_reads() {
    let _filters = stable_filters();
    block_on(async {
        let (db, _spy, reads) = movies("fills-blocked", false).await;
        block(&db).await;
        for document in burst(&db, "m1").await {
            assert_eq!(document.unwrap().get("name"), Some(&s("Alien")));
        }
        assert_eq!(reads.load(Ordering::SeqCst), 2);
        assert!(burst(&db, "missing").await.into_iter().all(|document| document.unwrap().is_empty()));
        assert_eq!(reads.load(Ordering::SeqCst), 4);
        // Nothing is kept: the next read reads the database.
        db.get_document(MOVIES, "m1", Vec::new(), false).await.unwrap();
        assert_eq!(reads.load(Ordering::SeqCst), 5);
    });
}

/// Dry runs of one process share a cache handle but not their rows. With nothing cached, only a
/// shared database read could hand one the other's.
#[cfg(feature = "overlay")]
#[test]
fn dry_runs_reading_the_same_document_at_once_each_read_their_own_row() {
    use crate::adapter::overlay::{Buffer, Overlay};
    block_on(async {
        let (live, spy, _reads) = movies("fills-dry-runs", false).await;
        block(&live).await;
        let stored = live.get_document(MOVIES, "m1", Vec::new(), false).await.unwrap();
        let run = |name: &'static str| {
            let buffer = Buffer::new();
            let mut seed = stored.clone();
            seed.put("name", s(name));
            buffer.seed(MOVIES, "m1", Some(seed));
            let delayed = Spy::new(Arc::new(Overlay::new(spy.inner().clone(), buffer)));
            delayed.delay(LATENCY);
            let dry = Database::new(delayed, live.cache());
            dry.set_authorization(live.authorization());
            (name, dry)
        };
        let runs = [run("Before"), run("After")];
        let reads = (0..READS).map(|read| {
            let (name, dry) = &runs[read % runs.len()];
            async move { (*name, dry.get_document(MOVIES, "m1", Vec::new(), false).await.unwrap()) }
        });
        for (name, document) in futures_util::future::join_all(reads).await {
            assert_eq!(document.get("name"), Some(&s(name)));
        }
    });
}

/// A read that begins after a write was acknowledged must not be answered by a database read
/// that began before it.
#[test]
fn a_read_that_arrives_after_a_write_does_not_take_an_older_shared_read() {
    block_on(async {
        use utopia_async::sync::oneshot;
        let (db, spy, _reads) = movies("fills-after-write", false).await;
        block(&db).await;
        spy.delay(Duration::ZERO);
        let old = db.get_document(MOVIES, "m1", Vec::new(), false).await.unwrap();
        let key = "fills-after-write".to_owned();
        let (started, running) = oneshot::channel();
        let (release, held) = oneshot::channel();
        let first = super::super::shared::read(key.clone(), || async move {
            started.send(()).unwrap();
            held.await.unwrap();
            Ok((old, false))
        });
        let later = async {
            running.await.unwrap();
            db.update_document(MOVIES, "m1", doc(vec![("name", s("Aliens"))])).await.unwrap();
            let read = super::super::shared::read(key, || async {
                Ok((db.get_document(MOVIES, "m1", Vec::new(), false).await?, false))
            });
            let release = async { release.send(()).unwrap() };
            futures_util::future::join(read, release).await.0
        };
        let (first, later) = futures_util::future::join(first, later).await;
        assert_eq!(first.unwrap().0.get("name"), Some(&s("Alien")));
        assert_eq!(later.unwrap().0.get("name"), Some(&s("Aliens")));
    });
}

/// A request dropped while it reads for others leaves the read to the next of them.
#[test]
fn a_dropped_shared_read_is_read_by_the_next_caller() {
    let _filters = stable_filters();
    block_on(async {
        let (db, spy, reads) = movies("fills-dropped", false).await;
        block(&db).await;
        // Every other read arrives long before the first is dropped, however busy the machine.
        spy.delay(LATENCY * 4);
        let dropped = utopia_async::timeout(LATENCY * 2, db.get_document(MOVIES, "m1", Vec::new(), false));
        let others = async {
            utopia_async::sleep(LATENCY / 10).await;
            burst(&db, "m1").await
        };
        let (dropped, others) = futures_util::future::join(dropped, others).await;
        assert!(dropped.is_err());
        for document in others {
            assert_eq!(document.unwrap().id(), "m1");
        }
        // The spy counts a read once its latency is over, so not the dropped one: one read
        // answered all the others.
        assert_eq!(reads.load(Ordering::SeqCst), 1);
    });
}
