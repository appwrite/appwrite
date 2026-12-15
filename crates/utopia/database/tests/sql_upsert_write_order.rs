//! An upsert writes its documents in the order given, so a batch may hand a
//! unique value from a stored document it updates to a document it creates
//! after it.
//!
//! PHP: `tests/unit/Documents/UpsertWriteOrderTest.php`.

#![cfg(feature = "sqlite")]

mod support;

use std::sync::Arc;

use serde_json::json;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::BATCH_SIZE;
use utopia_database::{Array, Attribute, Authorization, Collection, Database, Index, Permission, Role, Value};

use support::doc;

const COLLECTION: &str = "coupons";

#[utopia_async::test]
async fn a_batch_can_move_a_unique_value_from_an_updated_document_to_a_created_one() {
    let adapter = Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap();
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let database = Database::new(Arc::new(adapter), cache);
    database.set_authorization(Arc::new(Authorization::default()));
    database.set_database("order").set_namespace("upsert_order");
    database.create(None).await.unwrap();
    let permissions =
        vec![Permission::create(&Role::any()), Permission::read(&Role::any()), Permission::update(&Role::any())];
    let collection = Collection::create(
        COLLECTION,
        "",
        vec![Attribute::string("code", 32)],
        vec![],
        Some(permissions),
        false,
        Array::new(),
    )
    .unwrap();
    database.create_collection(collection).await.unwrap();
    database
        .create_index(COLLECTION, Index::unique("codeUnique", ["code"], vec![Some(32)], vec![]).unwrap())
        .await
        .unwrap();
    database.create_document(COLLECTION, doc(json!({"$id": "first", "code": "old"}))).await.unwrap();

    let upserted = database
        .upsert_documents(
            COLLECTION,
            vec![doc(json!({"$id": "first", "code": "new"})), doc(json!({"$id": "second", "code": "old"}))],
            BATCH_SIZE,
            None,
            None,
        )
        .await;

    assert_eq!(upserted.map_err(|error| error.message().to_owned()), Ok(2));
    let first = database.get_document(COLLECTION, "first", vec![], false).await.unwrap();
    assert_eq!(first.get("code"), Some(&Value::from("new")));
    let second = database.get_document(COLLECTION, "second", vec![], false).await.unwrap();
    assert_eq!(second.get("code"), Some(&Value::from("old")));
}
