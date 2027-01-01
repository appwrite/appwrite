//! `get_documents()`, on SQLite, whose collation ignores the case of an id, and on Memory, whose
//! ids are exact.

use std::collections::HashMap;
use std::sync::Arc;

use super::super::fixtures::{POSTS, Recorder, any, definition, hooks, memory_cache, no_cache, seed};
use super::super::testing::block_on;
use super::super::{Database, Hook};
use crate::adapter::memory::Memory;
use crate::adapter::sql::{Engine, Sql};
use crate::document::Document;
use crate::error::Kind;
use crate::event::Event;
use crate::value::string;

async fn sqlite() -> Database {
    let adapter = Sql::connect(Engine::Sqlite, crate::adapter::sql::driver::Config::memory()).await.expect("SQLite");
    hooks(Arc::new(adapter), no_cache()).await
}

/// What each id asked for found: the id as stored.
fn found(documents: &HashMap<String, Document>) -> Vec<(&str, &str)> {
    let mut found: Vec<_> = documents.iter().map(|(asked, document)| (asked.as_str(), document.id())).collect();
    found.sort_unstable();
    found
}

/// How many finds `ids` take, and what they find.
async fn finds(db: &Database, ids: &[&str]) -> (usize, HashMap<String, Document>) {
    let recorder = Recorder::new();
    db.add_hook(Hook::lifecycle(recorder.clone())).unwrap();
    let documents = db.get_documents(POSTS, ids).await.unwrap();
    (recorder.received(Event::DocumentFind).len(), documents)
}

#[test]
fn each_id_with_a_document_has_it_once() {
    block_on(async {
        for db in [sqlite().await, hooks(Arc::new(Memory::new()), no_cache()).await] {
            seed(&db, &["a", "b", "c"]).await;
            let documents = db.get_documents(POSTS, ["b", "gone", "", "a", "b", "0"]).await.unwrap();
            assert_eq!(found(&documents), [("a", "a"), ("b", "b")]);
            assert_eq!(documents["b"].get("title"), Some(&string("b")));
        }
    });
}

#[test]
fn more_ids_than_a_find_returns_by_default_or_a_query_takes_all_come_back() {
    block_on(async {
        let db = sqlite().await;
        let ids: Vec<String> = (0..60).map(|i| format!("doc{i}")).collect();
        seed(&db, &ids.iter().map(String::as_str).collect::<Vec<_>>()).await;
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let (queries, documents) = finds(&db, &ids).await;
        assert_eq!((queries, documents.len()), (1, 60));

        db.set_max_query_values(7);
        assert_eq!(db.get_documents(POSTS, &ids).await.unwrap().len(), 60);
    });
}

#[test]
fn an_id_the_engine_matches_in_another_case_has_the_document() {
    block_on(async {
        let db = sqlite().await;
        seed(&db, &["abc", "other"]).await;
        let documents = db.get_documents(POSTS, ["ABC", "other", "gone"]).await.unwrap();
        assert_eq!(found(&documents), [("ABC", "abc"), ("other", "other")]);

        // Whether the stored spelling is asked for too does not matter.
        let documents = db.get_documents(POSTS, ["ABC", "Abc", "abc"]).await.unwrap();
        assert_eq!(found(&documents), [("ABC", "abc"), ("Abc", "abc"), ("abc", "abc")]);
        db.set_max_query_values(1);
        let documents = db.get_documents(POSTS, ["ABC", "abc"]).await.unwrap();
        assert_eq!(found(&documents), [("ABC", "abc"), ("abc", "abc")]);
    });
}

#[test]
fn one_query_reads_them_and_one_more_confirms_what_is_missing() {
    block_on(async {
        let db = sqlite().await;
        seed(&db, &["a", "b"]).await;
        assert_eq!(finds(&db, &["a", "b"]).await.0, 1);
        let db = sqlite().await;
        seed(&db, &["a", "b"]).await;
        assert_eq!(finds(&db, &["a", "x", "y", "z"]).await.0, 2);
        // No row at all: nothing matched in any spelling, so there is nothing to confirm.
        let db = sqlite().await;
        assert_eq!(finds(&db, &["x", "y"]).await.0, 1);
        let db = sqlite().await;
        assert_eq!(finds(&db, &[]).await.0, 0);
    });
}

#[test]
fn one_variant_among_many_missing_ids_takes_few_queries() {
    block_on(async {
        let db = sqlite().await;
        seed(&db, &["a", "variant"]).await;
        let missing: Vec<String> = (0..255).map(|i| format!("gone{i}")).collect();
        let mut ids: Vec<&str> = missing.iter().map(String::as_str).collect();
        ids.extend(["a", "VARIANT"]);

        // The first read, one of the 256 missed, and one of each half on the way down to it.
        let (queries, documents) = finds(&db, &ids).await;
        assert_eq!(found(&documents), [("VARIANT", "variant"), ("a", "a")]);
        assert_eq!(queries, 1 + 1 + 2 * 8);
    });
}

#[test]
fn it_reads_past_the_document_cache() {
    block_on(async {
        let adapter = Arc::new(Memory::new());
        let db = hooks(adapter.clone(), memory_cache()).await;
        seed(&db, &["a"]).await;
        assert!(!db.get_document(POSTS, "a", Vec::new(), false).await.unwrap().is_empty());

        // Another process, whose cache is its own, deletes the document.
        let other = Database::new(adapter, no_cache());
        other.set_authorization(db.authorization());
        other.set_database(&db.database()).set_namespace(&db.namespace());
        assert!(other.delete_document(POSTS, "a").await.unwrap());

        assert!(!db.get_document(POSTS, "a", Vec::new(), false).await.unwrap().is_empty(), "the cache still has it");
        assert!(db.get_documents(POSTS, ["a"]).await.unwrap().is_empty());
    });
}

#[test]
fn a_failed_read_is_an_error_not_an_absence() {
    block_on(async {
        let db = sqlite().await;
        assert_eq!(db.get_documents("nowhere", ["a"]).await.unwrap_err().kind(), Kind::NotFound);

        db.create_collection(definition("closed", Vec::new(), any(&["create"]), false)).await.unwrap();
        assert_eq!(db.get_documents("closed", ["a"]).await.unwrap_err().kind(), Kind::Authorization);
    });
}
