//! utopia-php/database 10.4.0's `tests/unit/Documents/AllDigitAttributeKeysTest.php`: PHP
//! keys an all-digit attribute such as `0` or `333` by an integer, and every read, update and
//! copy keeps it as the attribute it is.

use std::sync::Arc;

use super::super::{BATCH_SIZE, Database};
use crate::adapter::Adapter;
use crate::adapter::memory::Memory;
use crate::adapter::sql::{Engine, Sql};
use crate::attribute::Attribute;
use crate::collection::Collection;
use crate::database::testing::block_on;
use crate::database::testing_memory::{crud, doc};
use crate::document::Document;
use crate::error::Kind;
use crate::index::Index;
use crate::permission::PermissionType;
use crate::query::Query;
use crate::validator::authorization::Authorization;
use crate::value::{Array, Str, Value, list};

const DIGITS: &str = "digits";

fn s(text: &str) -> Value {
    Value::Str(Str::from(text))
}

async fn sqlite() -> Arc<dyn Adapter> {
    Arc::new(Sql::connect(Engine::Sqlite, crate::adapter::sql::driver::Config::memory()).await.expect("SQLite"))
}

/// `database()`: `digits` with `title`, `0` and `333`, on `adapter`, shared under tenant 7 when
/// `shared`.
async fn database(adapter: Arc<dyn Adapter>, shared: bool, indexes: Vec<Index>) -> Database {
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let db = Database::new(adapter, cache);
    db.set_authorization(Arc::new(Authorization::new(true)));
    db.set_database(DIGITS).set_namespace(DIGITS);
    if shared {
        db.set_shared_tables(true).set_tenant(Value::Int(7));
    }
    db.create(None).await.expect("the database is created");
    db.authorization().disable();
    let attributes = vec![Attribute::string("title", 64), Attribute::string("0", 64), Attribute::string("333", 64)];
    let collection = Collection::create(DIGITS, DIGITS, attributes, indexes, Some(crud()), false, Array::new())
        .expect("a collection");
    db.create_collection(collection).await.expect("the collection is created");
    db
}

fn document(id: &str, title: &str, zero: &str, three: &str) -> Document {
    doc(vec![("$id", s(id)), ("title", s(title)), ("$permissions", list([])), ("0", s(zero)), ("333", s(three))])
}

fn values(document: &Document) -> [Option<Value>; 3] {
    ["title", "0", "333"].map(|key| document.get(key).cloned())
}

fn expected(title: &str, zero: &str, three: &str) -> [Option<Value>; 3] {
    [Some(s(title)), Some(s(zero)), Some(s(three))]
}

async fn adapters() -> Vec<(&'static str, Database)> {
    vec![
        ("sqlite", database(sqlite().await, false, Vec::new()).await),
        ("sqlite shared tables", database(sqlite().await, true, Vec::new()).await),
        ("memory", database(Arc::new(Memory::new()), false, Vec::new()).await),
    ]
}

#[test]
fn reads_return_the_stored_values() {
    block_on(async {
        for (name, db) in adapters().await {
            db.create_document(DIGITS, document("one", "first", "zero", "three")).await.unwrap();
            db.create_documents(DIGITS, vec![document("two", "second", "nought", "thirty")], BATCH_SIZE, None)
                .await
                .unwrap();
            let one = db.get_document(DIGITS, "one", Vec::new(), false).await.unwrap();
            assert_eq!(values(&one), expected("first", "zero", "three"), "{name}");
            let found = db.find(DIGITS, vec![Query::order_asc("title", None)], PermissionType::Read).await.unwrap();
            let found: Vec<_> = found.iter().map(values).collect();
            assert_eq!(found, [expected("first", "zero", "three"), expected("second", "nought", "thirty")], "{name}");
        }
    });
}

#[test]
fn updates_keep_and_target_the_right_attribute() {
    block_on(async {
        for (name, db) in adapters().await {
            db.create_document(DIGITS, document("one", "first", "zero", "three")).await.unwrap();
            db.create_document(DIGITS, document("two", "second", "nought", "thirty")).await.unwrap();

            db.update_document(DIGITS, "one", doc(vec![("title", s("renamed"))])).await.unwrap();
            let one = db.get_document(DIGITS, "one", Vec::new(), false).await.unwrap();
            assert_eq!(values(&one), expected("renamed", "zero", "three"), "{name}: another attribute's update");

            db.update_document(DIGITS, "one", doc(vec![("333", s("changed"))])).await.unwrap();
            let one = db.get_document(DIGITS, "one", Vec::new(), false).await.unwrap();
            assert_eq!(values(&one), expected("renamed", "zero", "changed"), "{name}: 333 lands on 333");

            let two = vec![Query::equal("$id", ["two"])];
            db.update_documents(DIGITS, doc(vec![("333", s("bulk"))]), two, BATCH_SIZE, None).await.unwrap();
            let two = db.get_document(DIGITS, "two", Vec::new(), false).await.unwrap();
            assert_eq!(values(&two), expected("second", "nought", "bulk"), "{name}: bulk update");
        }
    });
}

#[test]
fn a_copy_from_a_dedicated_to_a_shared_database_carries_the_values() {
    block_on(async {
        let source = database(sqlite().await, false, Vec::new()).await;
        let destination = database(sqlite().await, true, Vec::new()).await;
        source.create_document(DIGITS, document("one", "first", "zero", "three")).await.unwrap();
        let rows = source.find(DIGITS, Vec::new(), PermissionType::Read).await.unwrap();
        destination.create_documents(DIGITS, rows, BATCH_SIZE, None).await.unwrap();
        let one = destination.get_document(DIGITS, "one", Vec::new(), false).await.unwrap();
        assert_eq!(values(&one), expected("first", "zero", "three"));
    });
}

#[test]
fn a_bulk_update_cannot_duplicate_a_unique_all_digit_attribute() {
    block_on(async {
        let unique = Index::unique("_unique_333", ["333"], vec![], vec![]).unwrap();
        let db = database(Arc::new(Memory::new()), false, vec![unique]).await;
        db.create_document(DIGITS, document("one", "first", "zero", "three")).await.unwrap();
        db.create_document(DIGITS, document("two", "second", "nought", "thirty")).await.unwrap();
        let two = vec![Query::equal("$id", ["two"])];
        let error =
            db.update_documents(DIGITS, doc(vec![("333", s("three"))]), two, BATCH_SIZE, None).await.unwrap_err();
        assert_eq!(error.kind(), Kind::Unique);
    });
}
