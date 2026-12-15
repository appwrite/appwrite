//! Behaviour of the `Database` facade, the same cases on every adapter: a
//! schema, document reads and writes, queries, permissions, dates and tenancy as a
//! caller sees them, whatever stores the documents.

#![cfg(all(feature = "memory", feature = "sqlite"))]

mod support;

use std::sync::Arc;

use serde_json::json;
use utopia_database::adapter::memory::Memory;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::Hook;
use utopia_database::datetime::Timestamp;
use utopia_database::hook::{Permissions, Tenancy};
use utopia_database::{Adapter, Attribute, Authorization, Collection, Database, Document, Index, Kind, PermissionType};
use utopia_database::{Array, Query, Value};

use support::doc;

const COLLECTION: &str = "books";

/// A database named `library` on `adapter`, under `authorization`, with the
/// write hooks Appwrite adds: permissions, and the tenant of shared rows.
async fn open(adapter: Arc<dyn Adapter>, authorization: Arc<Authorization>, tenant: Option<i64>) -> Database {
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let database = Database::new(adapter, cache);
    database.set_authorization(authorization);
    database.set_database("library").set_namespace("test");
    database.add_hook(Hook::write(Arc::new(Permissions::new()))).unwrap();
    if let Some(tenant) = tenant {
        database.set_shared_tables(true).set_tenant(Value::Int(tenant));
        database.add_hook(Hook::write(Arc::new(Tenancy::default()))).unwrap();
    }
    database
}

/// Every role allowed, the checks off.
fn unchecked() -> Arc<Authorization> {
    let authorization = Authorization::new(true);
    authorization.disable();
    Arc::new(authorization)
}

/// The `books` collection: a title, a year and a flag, a unique title and a
/// key on the year, with permissions per document.
async fn books(database: &Database) {
    let attributes = vec![
        Attribute::string("title", 128).required(true),
        Attribute::integer("year").required(true),
        Attribute::boolean("available").required(false),
    ];
    let indexes = vec![
        Index::unique("title_unique", ["title"], vec![None], vec![None]).unwrap(),
        Index::key("year_key", ["year"], vec![None], vec![None]).unwrap(),
    ];
    let permissions = vec!["create(\"any\")".to_owned()];
    let collection =
        Collection::create(COLLECTION, "Books", attributes, indexes, Some(permissions), true, Array::new()).unwrap();
    database.create_collection(collection).await.unwrap();
}

fn book(id: &str, title: &str, year: i64, readers: &[&str]) -> Document {
    let permissions: Vec<String> = readers.iter().map(|role| format!("read(\"{role}\")")).collect();
    doc(json!({"$id": id, "title": title, "year": year, "available": true, "$permissions": permissions}))
}

fn ids(documents: &[Document]) -> Vec<&str> {
    documents.iter().map(Document::id).collect()
}

async fn schema(adapter: Arc<dyn Adapter>) {
    let database = open(adapter, unchecked(), None).await;
    database.create(None).await.unwrap();
    books(&database).await;
    database.create_attribute(COLLECTION, Attribute::string("author", 64).required(false)).await.unwrap();
    database
        .create_index(COLLECTION, Index::key("author_key", ["author"], vec![None], vec![None]).unwrap())
        .await
        .unwrap();

    let collection = database.get_collection(COLLECTION).await.unwrap();
    let attributes: Vec<&str> = collection.attributes().unwrap().iter().map(|a| a.key.as_str()).collect();
    assert_eq!(attributes, ["title", "year", "available", "author"]);
    let indexes: Vec<&str> = collection.indexes().unwrap().iter().map(|i| i.key.as_str()).collect();
    assert_eq!(indexes, ["title_unique", "year_key", "author_key"]);

    let duplicate = database.create_attribute(COLLECTION, Attribute::integer("year")).await.unwrap_err();
    assert_eq!(duplicate.kind(), Kind::Duplicate);

    database.delete_collection(COLLECTION).await.unwrap();
    assert_eq!(database.get_collection(COLLECTION).await.unwrap_err().kind(), Kind::NotFound);
}

async fn documents(adapter: Arc<dyn Adapter>) {
    let database = open(adapter, unchecked(), None).await;
    database.create(None).await.unwrap();
    books(&database).await;

    let created = database.create_document(COLLECTION, book("dune", "Dune", 1965, &["any"])).await.unwrap();
    assert_eq!(created.id(), "dune");
    assert!(created.get("$createdAt").is_some());

    let read = database.get_document(COLLECTION, "dune", vec![], false).await.unwrap();
    assert_eq!(read.get("title"), Some(&Value::from("Dune")));
    assert_eq!(read.get("year"), Some(&Value::Int(1965)));

    let duplicate = database.create_document(COLLECTION, book("dune", "Other", 2000, &["any"])).await.unwrap_err();
    assert!(duplicate.is_a(Kind::Duplicate));
    let unique = database.create_document(COLLECTION, book("copy", "Dune", 2000, &["any"])).await.unwrap_err();
    assert_eq!(unique.kind(), Kind::Unique);
    let invalid = database.create_document(COLLECTION, doc(json!({"$id": "untitled", "year": 1}))).await.unwrap_err();
    assert_eq!(invalid.kind(), Kind::Structure);

    let updated = database.update_document(COLLECTION, "dune", doc(json!({"year": 1966}))).await.unwrap();
    assert_eq!(updated.get("year"), Some(&Value::Int(1966)));
    let read = database.get_document(COLLECTION, "dune", vec![], false).await.unwrap();
    assert_eq!(read.get("title"), Some(&Value::from("Dune")));
    assert_eq!(read.get("year"), Some(&Value::Int(1966)));

    assert!(database.delete_document(COLLECTION, "dune").await.unwrap());
    assert!(database.get_document(COLLECTION, "dune", vec![], false).await.unwrap().is_empty());
}

async fn queries(adapter: Arc<dyn Adapter>) {
    let database = open(adapter, unchecked(), None).await;
    database.create(None).await.unwrap();
    books(&database).await;
    for (id, title, year) in
        [("a", "Dune", 1965), ("b", "Neuromancer", 1984), ("c", "Hyperion", 1989), ("d", "Solaris", 1961)]
    {
        database.create_document(COLLECTION, book(id, title, year, &["any"])).await.unwrap();
    }

    let read = PermissionType::Read;
    let found = database.find(COLLECTION, vec![Query::equal("title", ["Hyperion"])], read).await.unwrap();
    assert_eq!(ids(&found), ["c"]);
    let found = database
        .find(COLLECTION, vec![Query::greater_than("year", 1962), Query::order_asc("year", None)], read)
        .await
        .unwrap();
    assert_eq!(ids(&found), ["a", "b", "c"]);
    let found = database
        .find(COLLECTION, vec![Query::order_desc("year", None), Query::limit(2), Query::offset(1)], read)
        .await
        .unwrap();
    assert_eq!(ids(&found), ["b", "a"]);
    let found = database.find(COLLECTION, vec![Query::starts_with("title", "N")], read).await.unwrap();
    assert_eq!(ids(&found), ["b"]);

    assert_eq!(database.count(COLLECTION, vec![Query::less_than("year", 1970)], None).await.unwrap(), 2);
    let first = database.find_one(COLLECTION, vec![Query::order_asc("year", None)]).await.unwrap();
    assert_eq!(first.id(), "d");
}

async fn permissions(adapter: Arc<dyn Adapter>) {
    let authorization = Arc::new(Authorization::new(true));
    authorization.add_role("any");
    let database = open(adapter, authorization.clone(), None).await;
    authorization.skip_sync(|| authorization.disable());
    database.create(None).await.unwrap();
    books(&database).await;
    database.create_document(COLLECTION, book("public", "Dune", 1965, &["any"])).await.unwrap();
    database.create_document(COLLECTION, book("private", "Hyperion", 1989, &["user:alice"])).await.unwrap();
    authorization.enable();

    let found = database.find(COLLECTION, vec![], PermissionType::Read).await.unwrap();
    assert_eq!(ids(&found), ["public"]);
    assert!(database.get_document(COLLECTION, "private", vec![], false).await.unwrap().is_empty());

    authorization.add_role("user:alice");
    let found = database.find(COLLECTION, vec![Query::order_asc("year", None)], PermissionType::Read).await.unwrap();
    assert_eq!(ids(&found), ["public", "private"]);
    assert_eq!(database.get_document(COLLECTION, "private", vec![], false).await.unwrap().id(), "private");

    let denied = database.update_document(COLLECTION, "private", doc(json!({"year": 1990}))).await.unwrap_err();
    assert_eq!(denied.kind(), Kind::Authorization);
}

async fn dates(adapter: Arc<dyn Adapter>) {
    let database = open(adapter, unchecked(), None).await;
    database.create(None).await.unwrap();
    let attributes = vec![Attribute::datetime("published").required(false)];
    let collection = Collection::create("editions", "Editions", attributes, vec![], None, true, Array::new()).unwrap();
    database.create_collection(collection).await.unwrap();

    let first = Timestamp::parse("2024-01-02T05:04:05.678+02:00").unwrap();
    let later = first.add_seconds(86_400);
    for (id, at) in [("later", later), ("first", first)] {
        let mut edition = doc(json!({"$id": id, "$permissions": ["read(\"any\")"]}));
        edition.put("published", at.into());
        database.create_document("editions", edition).await.unwrap();
    }

    let read = database.get_document("editions", "first", vec![], false).await.unwrap();
    assert_eq!(read.get("published"), Some(&Value::from("2024-01-02T03:04:05.678+00:00")));
    assert_eq!(Timestamp::of(read.get("published")), Some(first));
    let created = Timestamp::of(read.get("$createdAt")).unwrap();
    assert!(created > later && created <= Timestamp::now());

    let found = database
        .find(
            "editions",
            vec![Query::greater_than("published", first.format()), Query::order_asc("published", None)],
            PermissionType::Read,
        )
        .await
        .unwrap();
    assert_eq!(ids(&found), ["later"]);
    let found =
        database.find("editions", vec![Query::order_asc("published", None)], PermissionType::Read).await.unwrap();
    let dates: Vec<Option<Timestamp>> = found.iter().map(|edition| Timestamp::of(edition.get("published"))).collect();
    assert_eq!(dates, [Some(first), Some(later)]);
}

async fn tenants(adapter: Arc<dyn Adapter>) {
    let database = open(adapter, unchecked(), Some(1)).await;
    database.create(None).await.unwrap();
    books(&database).await;
    database.create_document(COLLECTION, book("dune", "Dune", 1965, &["any"])).await.unwrap();

    database.set_tenant(Value::Int(2));
    assert_eq!(database.get_collection(COLLECTION).await.unwrap_err().kind(), Kind::NotFound);
    books(&database).await;
    assert!(database.get_document(COLLECTION, "dune", vec![], false).await.unwrap().is_empty());
    database.create_document(COLLECTION, book("dune", "Dune", 1965, &["any"])).await.unwrap();
    database.create_document(COLLECTION, book("hyperion", "Hyperion", 1989, &["any"])).await.unwrap();
    assert_eq!(database.count(COLLECTION, vec![], None).await.unwrap(), 2);

    database.set_tenant(Value::Int(1));
    assert_eq!(database.count(COLLECTION, vec![], None).await.unwrap(), 1);
}

/// Runs every case on the adapter `$adapter` builds, a fresh one per case.
macro_rules! suite {
    ($name:ident, $adapter:expr) => {
        mod $name {
            use super::*;

            #[utopia_async::test]
            async fn schema() {
                super::schema($adapter).await;
            }

            #[utopia_async::test]
            async fn documents() {
                super::documents($adapter).await;
            }

            #[utopia_async::test]
            async fn queries() {
                super::queries($adapter).await;
            }

            #[utopia_async::test]
            async fn permissions() {
                super::permissions($adapter).await;
            }

            #[utopia_async::test]
            async fn dates() {
                super::dates($adapter).await;
            }

            #[utopia_async::test]
            async fn tenants() {
                super::tenants($adapter).await;
            }
        }
    };
}

suite!(memory, Arc::new(Memory::new()) as Arc<dyn Adapter>);
suite!(sqlite, Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap()) as Arc<dyn Adapter>);
