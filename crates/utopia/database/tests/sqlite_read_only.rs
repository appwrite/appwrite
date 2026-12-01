//! A read-only adapter (`Adapter::set_read_only`, Rust only): reads run,
//! and every statement that does not read is refused before it runs,
//! including raw mutations, which no hook sees.

#![cfg(feature = "sqlite")]

use std::sync::Arc;

use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Attribute, Authorization, Collection, Database, Document, PermissionType, Value};
use utopia_query::builder::Statement;

async fn database() -> Database {
    let adapter = Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap();
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
    let db = Database::new(Arc::new(adapter), cache);
    db.set_authorization(Arc::new(Authorization::new(false)));
    db.set_database("main").set_namespace("ns");
    db.create(None).await.unwrap();
    let collection = Collection::create(
        "items",
        "items",
        vec![Attribute::string("name", 64)],
        vec![],
        None,
        false,
        Default::default(),
    )
    .unwrap();
    db.create_collection(collection).await.unwrap();
    let mut item = Document::default();
    item.put("$id", Value::from("i1"));
    item.put("name", Value::from("first"));
    db.create_document("items", item).await.unwrap();
    db
}

fn refused(error: utopia_database::Error) {
    assert!(error.message().contains("read-only"), "{error:?}");
}

#[utopia_async::test]
async fn a_read_only_database_reads_and_refuses_every_write() {
    let db = database().await;
    db.set_read_only(true);

    assert_eq!(db.find("items", vec![], PermissionType::Read).await.unwrap().len(), 1);
    assert!(!db.get_document("items", "i1", vec![], false).await.unwrap().is_empty());
    assert_eq!(db.query(&Statement::new("SELECT _uid FROM ns_items", Vec::new())).await.unwrap().len(), 1);

    let mut updates = Document::default();
    updates.put("name", Value::from("changed"));
    refused(db.update_document("items", "i1", updates).await.unwrap_err());
    let mut item = Document::default();
    item.put("$id", Value::from("i2"));
    refused(db.create_document("items", item).await.unwrap_err());
    refused(db.delete_document("items", "i1").await.unwrap_err());
    refused(db.mutate(&Statement::new("UPDATE ns_items SET name = 'changed'", Vec::new())).await.unwrap_err());
    refused(db.mutate(&Statement::new("DELETE FROM ns_items", Vec::new())).await.unwrap_err());

    db.set_read_only(false);
    let items = db.find("items", vec![], PermissionType::Read).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].get("name"), Some(&Value::from("first")));
    assert_eq!(db.mutate(&Statement::new("UPDATE ns_items SET name = 'changed'", Vec::new())).await.unwrap(), 1);
}
