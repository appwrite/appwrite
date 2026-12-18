//! A document's cache slot read alongside its collection's definition: what
//! changes in between (the definition, its epoch, the collection itself, the
//! document) leaves the read answering as reading the slot after the
//! definition does, and nothing read ahead is cached.

use std::sync::Arc;
use std::time::Duration;

use futures_util::future::BoxFuture;

use super::s;
use crate::adapter::memory::Memory;
use crate::attribute::Attribute;
use crate::cache::testing::Leasable;
use crate::database::Database;
use crate::database::testing::block_on;
use crate::database::testing_memory::{collection, crud, doc, unique};
use crate::document::Document;
use crate::error::Result;
use crate::validator::authorization::Authorization;

const MOVIES: &str = "movies";

/// A database over `adapter` and `cache` on namespace `namespace`.
fn over(adapter: Arc<Memory>, cache: Arc<Leasable>, namespace: &str) -> Database {
    let db = Database::new(adapter, Arc::new(utopia_cache::Cache::from_dyn(cache)));
    db.set_authorization(Arc::new(Authorization::new(true)));
    db.authorization().add_role("any");
    db.set_database("prefetch").set_namespace(namespace);
    db
}

/// `movies` with `m1` stored, its definition and document cached; the
/// engine and the cache, to build a second database over them.
async fn movies() -> (Database, Arc<Memory>, Arc<Leasable>, String) {
    let (engine, cache, namespace) = (Arc::new(Memory::new()), Leasable::new(), format!("prefetch_{}", unique()));
    let db = over(engine.clone(), cache.clone(), &namespace);
    db.create(None).await.unwrap();
    collection(&db, MOVIES, vec![Attribute::string("name", 64)], crud(), false).await;
    db.create_document(MOVIES, doc(vec![("$id", s("m1")), ("name", s("Alien"))])).await.unwrap();
    for _ in 0..2 {
        assert_eq!(db.get_document(MOVIES, "m1", Vec::new(), false).await.unwrap().id(), "m1");
    }
    (db, engine, cache, namespace)
}

/// Reads `m1` while `change` runs once its slot was read and before the
/// definition is: the read's answer.
async fn raced(
    db: &Database,
    cache: &Leasable,
    change: impl FnOnce(Database) -> BoxFuture<'static, ()> + Send + 'static,
) -> Result<Document> {
    let slot_read = Arc::new(utopia_async::sync::Notify::new());
    let seen = slot_read.clone();
    cache.on_load(move |key, _| {
        if key.ends_with(":movies:m1") {
            seen.notify_one();
        }
        None
    });
    let other = db.clone();
    cache.before_next_load(":_metadata:movies", async move {
        utopia_async::timeout(Duration::from_secs(5), slot_read.notified())
            .await
            .expect("the document's slot is read before its definition");
        change(other).await;
    });
    let read = db.get_document(MOVIES, "m1", Vec::new(), false).await;
    cache.on_load(|_, _| None);
    read
}

/// The read as made after the change, without reading ahead: once through
/// the cache, and once on a database without one.
async fn sequential(db: &Database, engine: Arc<Memory>, namespace: &str) -> (Result<Document>, Result<Document>) {
    let cached = match db.get_collection(MOVIES).await {
        Ok(definition) => db.read_document(&definition, "m1", Vec::new(), false).await.map(|(d, _)| d),
        Err(e) => Err(e),
    };
    let uncached = Database::new(engine, Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))));
    uncached.set_authorization(Arc::new(Authorization::new(true)));
    uncached.authorization().add_role("any");
    uncached.set_database("prefetch").set_namespace(namespace);
    (cached, uncached.get_document(MOVIES, "m1", Vec::new(), false).await)
}

fn same(raced: &Result<Document>, expected: &Result<Document>) {
    match (raced, expected) {
        (Ok(a), Ok(b)) => assert_eq!(format!("{a:?}"), format!("{b:?}")),
        (Err(a), Err(b)) => assert_eq!((a.kind(), a.message()), (b.kind(), b.message())),
        _ => panic!("{raced:?} != {expected:?}"),
    }
}

#[test]
fn an_attribute_added_in_between_reads_as_the_definition_after() {
    let _filters = crate::database::fixtures::stable_filters();
    block_on(async {
        let (db, engine, cache, namespace) = movies().await;
        let read = raced(&db, &cache, |other| {
            Box::pin(async move {
                other.create_attribute(MOVIES, Attribute::string("year", 16)).await.unwrap();
            })
        })
        .await;
        assert!(read.as_ref().unwrap().has("year"));
        let (cached, uncached) = sequential(&db, engine, &namespace).await;
        same(&read, &cached);
        same(&read, &uncached);
    });
}

#[test]
fn an_epoch_retired_in_between_reads_the_document_again() {
    let _filters = crate::database::fixtures::stable_filters();
    block_on(async {
        let (db, engine, cache, namespace) = movies().await;
        // The slot keeps a copy the engine no longer has: served only under its epoch.
        engine_rename(&engine, &namespace, "Aliens").await;
        let read = raced(&db, &cache, |other| {
            Box::pin(async move {
                other.purge_cached_collection(MOVIES).await.unwrap();
            })
        })
        .await;
        assert_eq!(read.as_ref().unwrap().get("name"), Some(&s("Aliens")));
        let (cached, uncached) = sequential(&db, engine, &namespace).await;
        same(&read, &cached);
        same(&read, &uncached);
    });
}

#[test]
fn a_collection_deleted_in_between_is_not_found() {
    let _filters = crate::database::fixtures::stable_filters();
    block_on(async {
        let (db, engine, cache, namespace) = movies().await;
        let read = raced(&db, &cache, |other| {
            Box::pin(async move {
                other.delete_collection(MOVIES).await.unwrap();
            })
        })
        .await;
        assert_eq!(read.as_ref().unwrap_err().message(), "Collection not found");
        let (cached, uncached) = sequential(&db, engine, &namespace).await;
        same(&read, &cached);
        same(&read, &uncached);
    });
}

/// A write after the slot was read is after the read: the read answers as
/// one that read the slot just before the write, and leaves the cache
/// answering the write's document.
#[test]
fn a_document_written_after_its_slot_was_read_is_read_as_before_it() {
    let _filters = crate::database::fixtures::stable_filters();
    block_on(async {
        let (db, engine, cache, namespace) = movies().await;
        let before = db.get_document(MOVIES, "m1", Vec::new(), false).await;
        let read = raced(&db, &cache, |other| {
            Box::pin(async move {
                let mut movie = other.get_document(MOVIES, "m1", Vec::new(), false).await.unwrap();
                movie.put("name", s("Aliens"));
                other.update_document(MOVIES, "m1", movie).await.unwrap();
            })
        })
        .await;
        same(&read, &before);
        let (cached, uncached) = sequential(&db, engine, &namespace).await;
        assert_eq!(cached.as_ref().unwrap().get("name"), Some(&s("Aliens")));
        same(&cached, &uncached);
    });
}

/// Renames `m1` in the engine only, as a write the cache did not see.
async fn engine_rename(engine: &Arc<Memory>, namespace: &str, name: &str) {
    let direct = Database::new(engine.clone(), Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))));
    direct.set_authorization(Arc::new(Authorization::new(true)));
    direct.authorization().add_role("any");
    direct.set_database("prefetch").set_namespace(namespace);
    let mut movie = direct.get_document(MOVIES, "m1", Vec::new(), false).await.unwrap();
    movie.put("name", s(name));
    direct.update_document(MOVIES, "m1", movie).await.unwrap();
}
