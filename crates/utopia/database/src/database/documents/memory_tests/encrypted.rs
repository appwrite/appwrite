//! PHP: `DocumentTests::testUpdateDocumentsKeepsEachDocumentsOwnEncoding` and
//! `testUpdateDocumentsChecksEachDocumentsOwnEncodingSize` (utopia-php/database#1125), with a
//! batch whose rows belong to different projects, as platform rows do: a bulk update writes each
//! row the `encrypt` encoding of its own document.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;

use super::s;
use crate::attribute::Attribute;
use crate::cache::testing::{Leasable, over};
use crate::database::cache_fixtures::database_over;
use crate::database::filters::{Filter, remove_global_filter};
use crate::database::observed::Observed;
use crate::database::spy::{Spy, Stage};
use crate::database::testing::block_on;
use crate::database::testing_memory::{collection, database_on, doc};
use crate::database::{Database, Finally};
use crate::document::Document;
use crate::error::{Error, Kind, Result};
use crate::permission::Permission;
use crate::query::Query;
use crate::role::Role;
use crate::value::{Value, to_text};

const SECRETS: &str = "secrets";

/// Stands in for encryption with a project's key: the value carries the project and the id of
/// the row it is written to, so a value encoded for another row or project reads differently.
struct Bound;

#[async_trait]
impl Filter for Bound {
    async fn encode(&self, value: Value, document: &Document, _: &Database, _: &str, _: &str) -> Result<Value> {
        let project = document.get("project").map(to_text).unwrap_or_default();
        Ok(s(&format!("{}@{project}:{}", to_text(&value), document.id())))
    }

    async fn decode(&self, value: Value, _: &Document, _: &Database, _: &str, _: &str) -> Result<Value> {
        Ok(value)
    }

    fn signature(&self) -> String {
        "bound:bound".to_owned()
    }
}

fn row(id: &str, project: &str, position: i64) -> Document {
    doc(vec![
        ("$id", s(id)),
        ("project", s(project)),
        ("secret", s("before")),
        ("note", s("before")),
        ("name", s("before")),
        ("position", Value::Int(position)),
    ])
}

/// `secrets`, with `secret` and `note` (default `fallback`) encrypted, of size `size`.
async fn secrets(spy: Arc<Spy>, size: i64) -> Database {
    let db = database_on(spy, "encrypted").await;
    create_secrets(&db, size).await;
    db
}

async fn create_secrets(db: &Database, size: i64) {
    let mut secret = Attribute::string("secret", size);
    secret.filters = vec!["encrypt".to_owned()];
    let mut note = Attribute::string("note", size);
    note.filters = vec!["encrypt".to_owned()];
    note.default = s("fallback");
    let any = Role::any();
    let permissions = vec![Permission::create(&any), Permission::read(&any), Permission::update(&any)];
    let attributes = vec![
        secret,
        note,
        Attribute::string("project", 16),
        Attribute::string("name", 100),
        Attribute::integer("position"),
    ];
    collection(db, SECRETS, attributes, permissions, false).await;
}

async fn read(db: &Database, id: &str) -> Document {
    db.get_document(SECRETS, id, Vec::new(), false).await.unwrap()
}

#[test]
fn a_bulk_update_writes_each_row_its_own_encoding() {
    let _filters = crate::database::fixtures::global_filters();
    Database::add_filter("encrypt", Arc::new(Bound));
    let _restore = Finally::new(|| remove_global_filter("encrypt"));
    block_on(async {
        let db = secrets(Spy::memory(), 100).await;
        let rows = vec![row("a", "alpha", 0), row("b", "beta", 1), row("c", "alpha", 2), row("d", "beta", 3)];
        db.create_documents(SECRETS, rows, 100, None).await.unwrap();

        let updates = doc(vec![("secret", s("after")), ("note", Value::Null), ("name", s("after"))]);
        let count = db.update_documents(SECRETS, updates, vec![Query::less_than("position", 3)], 100, None);
        assert_eq!(count.await.unwrap(), 3);

        for (project, id) in [("alpha", "a"), ("beta", "b"), ("alpha", "c")] {
            let document = read(&db, id).await;
            assert_eq!(document.get("secret"), Some(&s(&format!("after@{project}:{id}"))), "secret of {id}");
            assert!(matches!(document.get("note"), None | Some(Value::Null)), "an explicit null stays null on {id}");
            assert_eq!(document.get("name"), Some(&s("after")), "name of {id}");
        }
        let untouched = read(&db, "d").await;
        assert_eq!(untouched.get("secret"), Some(&s("before@beta:d")));
        assert_eq!(untouched.get("note"), Some(&s("before@beta:d")));
        assert_eq!(untouched.get("name"), Some(&s("before")));
    });
}

#[test]
fn a_bulk_update_checks_each_rows_own_encoding_size() {
    let _filters = crate::database::fixtures::global_filters();
    Database::add_filter("encrypt", Arc::new(Bound));
    let _restore = Finally::new(|| remove_global_filter("encrypt"));
    block_on(async {
        let db = secrets(Spy::memory(), 12).await;
        db.create_documents(SECRETS, vec![row("a", "p", 0), row("bb", "p", 1)], 100, None).await.unwrap();

        // `12345678@p:a` fits the size of 12, `12345678@p:bb` does not: neither row is written.
        let refused = db.update_documents(SECRETS, doc(vec![("secret", s("12345678"))]), Vec::new(), 100, None);
        assert_eq!(refused.await.unwrap_err().kind(), Kind::Structure);
        assert_eq!(read(&db, "a").await.get("secret"), Some(&s("before@p:a")));
        assert_eq!(read(&db, "bb").await.get("secret"), Some(&s("before@p:bb")));

        let written = db.update_documents(SECRETS, doc(vec![("secret", s("1234567"))]), Vec::new(), 100, None);
        assert_eq!(written.await.unwrap(), 2);
        assert_eq!(read(&db, "a").await.get("secret"), Some(&s("1234567@p:a")));
        assert_eq!(read(&db, "bb").await.get("secret"), Some(&s("1234567@p:bb")));
    });
}

#[test]
fn a_bulk_update_without_an_encrypted_value_stays_one_write() {
    let _filters = crate::database::fixtures::global_filters();
    Database::add_filter("encrypt", Arc::new(Bound));
    let _restore = Finally::new(|| remove_global_filter("encrypt"));
    block_on(async {
        let spy = Spy::memory();
        let db = secrets(spy.clone(), 100).await;
        db.create_documents(SECRETS, vec![row("a", "alpha", 0), row("b", "beta", 1)], 100, None).await.unwrap();

        spy.clear();
        let plain = db.update_documents(SECRETS, doc(vec![("name", s("after"))]), Vec::new(), 100, None);
        assert_eq!(plain.await.unwrap(), 2);
        assert_eq!(spy.count("updateDocuments"), 1, "one write for the batch");

        spy.clear();
        let secret = db.update_documents(SECRETS, doc(vec![("secret", s("after"))]), Vec::new(), 100, None);
        assert_eq!(secret.await.unwrap(), 2);
        assert_eq!(spy.count("updateDocuments"), 2, "one write per row");
        assert_eq!(read(&db, "a").await.get("secret"), Some(&s("after@alpha:a")));
        assert_eq!(read(&db, "b").await.get("secret"), Some(&s("after@beta:b")));
    });
}

#[test]
fn a_mirrored_bulk_update_encrypts_each_destination_row_itself() {
    let _filters = crate::database::fixtures::global_filters();
    Database::add_filter("encrypt", Arc::new(Bound));
    let _restore = Finally::new(|| remove_global_filter("encrypt"));
    block_on(async {
        let definition = secrets(Spy::memory(), 100).await.get_collection(SECRETS).await.unwrap();
        let source = crate::database::testing_memory::memory("source").await;
        let destination = crate::database::testing_memory::memory("destination").await;
        let mirror = crate::mirror::Mirror::new(source, Some(destination.clone()), Vec::new());
        mirror.create_collection(definition).await.unwrap();
        mirror.create_documents(SECRETS, vec![row("a", "alpha", 0), row("b", "beta", 1)], 100, None).await.unwrap();

        let updates = doc(vec![("secret", s("after")), ("name", s("after"))]);
        assert_eq!(mirror.update_documents(SECRETS, updates, Vec::new(), 100, None).await.unwrap(), 2);

        for (project, id) in [("alpha", "a"), ("beta", "b")] {
            let copy = destination.get_document(SECRETS, id, Vec::new(), false).await.unwrap();
            assert_eq!(copy.get("secret"), Some(&s(&format!("after@{project}:{id}"))), "destination secret of {id}");
            assert_eq!(copy.get("name"), Some(&s("after")), "destination name of {id}");
        }
    });
}

/// PHP: `BulkUpdateWithoutTransactionTest` (utopia-php/database#1129). Without a transaction what
/// each write stored stays stored, so the cache must not keep answering what a row held before.
/// `failing` is the write that fails, before or after storing its row.
fn a_failed_bulk_update_leaves_no_stale_row(failing: usize, stage: Stage, stored: [&str; 2]) {
    let _filters = crate::database::fixtures::global_filters();
    Database::add_filter("encrypt", Arc::new(Bound));
    let _restore = Finally::new(|| remove_global_filter("encrypt"));
    block_on(async {
        let spy = Spy::memory();
        let adapter = Observed::new(spy.clone());
        let db = database_over(adapter.clone(), over(&Leasable::new())).await;
        create_secrets(&db, 100).await;
        db.create_documents(SECRETS, vec![row("a", "p", 0), row("b", "p", 1)], 100, None).await.unwrap();
        // Cached before the update, so a read after it is stale unless the update retires it.
        for id in ["a", "b"] {
            read(&db, id).await;
        }

        adapter.without_transactions();
        let writes = AtomicUsize::new(0);
        spy.intercept(move |seen| {
            let fails = seen.method == "updateDocuments"
                && seen.stage == stage
                && writes.fetch_add(1, Ordering::SeqCst) + 1 == failing;
            if fails { Err(Error::database("write failed")) } else { Ok(()) }
        });
        let updates = doc(vec![("secret", s("after")), ("name", s("after"))]);
        let failed = db.update_documents(SECRETS, updates, Vec::new(), 100, None);
        assert_eq!(failed.await.unwrap_err().message(), "write failed");

        for (id, stored) in ["a", "b"].into_iter().zip(stored) {
            let document = read(&db, id).await;
            assert_eq!(document.get("secret"), Some(&s(&format!("{stored}@p:{id}"))), "secret of {id}");
            assert_eq!(document.get("name"), Some(&s(stored)), "name of {id}");
        }
    });
}

#[test]
fn a_bulk_update_whose_later_write_fails_leaves_no_stale_row() {
    a_failed_bulk_update_leaves_no_stale_row(2, Stage::Before, ["after", "before"]);
}

#[test]
fn a_bulk_update_whose_write_fails_after_storing_leaves_no_stale_row() {
    a_failed_bulk_update_leaves_no_stale_row(1, Stage::After, ["after", "before"]);
}
