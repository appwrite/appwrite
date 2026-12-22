//! Reads of an attribute whose stored value is bound to its row, as Appwrite's `encrypt` binds a
//! value to its collection and `$id` (appwrite-labs/cloud#9211): an aggregate but `count`, a group
//! and a distinct read of one are refused, and a joined select decodes with the joined `$id`.
//! Ports utopia-php/database#1129's EncryptedReadTests.

#![cfg(feature = "sqlite")]

use std::sync::Arc;

use async_trait::async_trait;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::Filter;
use utopia_database::filter::Callback;
use utopia_database::{Adapter, Attribute, Authorization, Collection, Database, Document, Error, Kind, Query, Value};

/// A stand-in for `encrypt`, registered under its name: the stored value is `<collection>|<$id>|<plain>`, and it reads only
/// in the row it was stored for.
struct Bound;

#[async_trait]
impl Filter for Bound {
    async fn encode(&self, value: Value, _: &Document, _: &Database) -> utopia_database::Result<Value> {
        Ok(value)
    }

    async fn decode(&self, value: Value, document: &Document, _: &Database, _: &str) -> utopia_database::Result<Value> {
        let stored = utopia_database::value::to_text(&value);
        let prefix = format!("{}|{}|", document.collection(), document.id());
        match stored.strip_prefix(&prefix) {
            Some(plain) if !document.id().is_empty() => Ok(Value::from(plain)),
            _ => Err(Error::new(Kind::Runtime, format!("'{stored}' is not bound to {prefix}"))),
        }
    }

    fn signature(&self) -> String {
        "bound:bound".to_owned()
    }
}

fn cache() -> Arc<utopia_cache::Cache> {
    Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)))
}

fn authorization() -> Arc<Authorization> {
    let authorization = Authorization::new(true);
    authorization.disable();
    Arc::new(authorization)
}

fn bound(key: &str) -> Attribute {
    let mut attribute = Attribute::string(key, 128);
    attribute.filters.push("encrypt".to_owned());
    attribute
}

/// A reader whose `encrypt` is [`Bound`], and a writer on the same tables that stores values as
/// given.
async fn databases() -> (Database, Database) {
    Database::add_filter("encrypt", Arc::new(Bound));
    let adapter: Arc<dyn Adapter> = Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap());
    let reader = Database::new(adapter.clone(), cache());
    let writer = Database::with_filters(adapter, cache(), vec![Arc::new(Callback::new("encrypt", Ok, Ok))]).unwrap();
    for database in [&reader, &writer] {
        database.set_authorization(authorization());
        database.set_database("appwrite");
        database.set_namespace("test");
    }
    reader.create(None).await.unwrap();
    for (id, attributes) in [
        ("customers", vec![Attribute::string("name", 64), Attribute::integer("rank"), bound("secret")]),
        ("notes", vec![Attribute::string("customerId", 64), bound("secret")]),
    ] {
        let collection = Collection::create(id, id, attributes, vec![], None, false, Default::default()).unwrap();
        reader.create_collection(collection).await.unwrap();
    }
    for (collection, id, pairs) in [
        ("customers", "c1", [("name", "ann"), ("secret", "customers|c1|red")]),
        ("customers", "c2", [("name", "bob"), ("secret", "customers|c2|blue")]),
        ("notes", "n1", [("customerId", "c1"), ("secret", "notes|n1|one")]),
        ("notes", "n2", [("customerId", "c2"), ("secret", "notes|n2|two")]),
    ] {
        let mut document = Document::default();
        document.put("$id", Value::from(id));
        for (key, value) in pairs {
            document.put(key, Value::from(value));
        }
        if collection == "customers" {
            document.put("rank", Value::Int(if id == "c1" { 1 } else { 2 }));
        }
        writer.create_document(collection, document).await.unwrap();
    }
    (reader, writer)
}

fn text(row: &utopia_database::Array, key: &str) -> String {
    row.get_str(key).map(utopia_database::value::to_text).unwrap_or_default()
}

fn keys(row: &utopia_database::Array) -> Vec<String> {
    row.keys()
        .map(|key| match key {
            php_std::types::KeyRef::Int(i) => i.to_string(),
            php_std::types::KeyRef::Str(s) => String::from_utf8_lossy(s).into_owned(),
        })
        .collect()
}

fn note() -> Query {
    Query::join("notes", "note", vec![Query::on("$id", "customerId", "=")]).unwrap()
}

#[utopia_async::test]
async fn a_bound_attribute_is_not_aggregated_but_counted() {
    let (reader, _writer) = databases().await;
    let refused = reader.aggregate("customers", vec![Query::max("secret", "top")]).await.unwrap_err();
    assert_eq!(refused.to_string(), "Invalid query: Cannot aggregate encrypted attribute: secret");
    let rows = reader.aggregate("customers", vec![Query::count("secret", "total")]).await.unwrap();
    assert_eq!(text(&rows[0], "total"), "2");
}

/// The decoded rows of a `find()`, each as its keys and their text, in the order read.
async fn found(reader: &Database, queries: Vec<Query>) -> Vec<Vec<(String, String)>> {
    let documents = reader.find("customers", queries, utopia_database::PermissionType::Read).await.unwrap();
    documents
        .iter()
        .map(|document| {
            let row = document.array_copy();
            keys(&row).into_iter().map(|key| (key.clone(), text(&row, &key))).collect()
        })
        .collect()
}

/// A group of an encrypted attribute would be a group of its document: its values are stored with a random IV
/// (`testGroupByRefusesAnEncryptedAttribute`).
#[utopia_async::test]
async fn group_by_refuses_a_bound_attribute() {
    let (reader, writer) = databases().await;
    let codes = Collection::create(
        "codes",
        "codes",
        vec![Attribute::string("customerId", 64), bound("code")],
        vec![],
        None,
        false,
        Default::default(),
    )
    .unwrap();
    reader.create_collection(codes).await.unwrap();
    let mut code = Document::default();
    code.put("$id", Value::from("k1"));
    code.put("customerId", Value::from("c1"));
    code.put("code", Value::from("codes|k1|x"));
    writer.create_document("codes", code).await.unwrap();
    let codes = || Query::join("codes", "k", vec![Query::on("$id", "customerId", "=")]).unwrap();

    for (attribute, queries) in [
        ("secret", vec![Query::group_by(["secret"])]),
        ("note.secret", vec![note(), Query::group_by(["name", "note.secret"])]),
        ("code", vec![codes(), Query::group_by(["code"])]),
    ] {
        let mut queries = queries;
        queries.push(Query::count("*", "total"));
        let refused = reader.aggregate("customers", queries).await.unwrap_err();
        assert_eq!(refused.kind(), Kind::Query, "{attribute}: {refused}");
        assert_eq!(refused.to_string(), format!("Invalid query: Cannot group by encrypted attribute: {attribute}"));
    }

    let rows = reader
        .aggregate("customers", vec![Query::count("secret", "secrets"), Query::group_by(["name"])])
        .await
        .unwrap();
    let counts: Vec<String> = rows.iter().map(|row| text(row, "secrets")).collect();
    assert_eq!(counts, ["1", "1"]);
}

/// A distinct read compares stored values, and an encrypted value is stored with a random IV
/// (`testDistinctRefusesAnEncryptedSelection`).
#[utopia_async::test]
async fn distinct_refuses_a_bound_selection() {
    let (reader, _writer) = databases().await;
    for (attribute, queries) in [
        ("secret", vec![Query::select(["secret"])]),
        ("secret", vec![Query::select(["$id", "secret"])]),
        ("note.secret", vec![note(), Query::select(["name", "note.secret"])]),
    ] {
        let mut queries = queries;
        queries.push(Query::distinct());
        let refused = reader.find("customers", queries, utopia_database::PermissionType::Read).await.unwrap_err();
        assert_eq!(refused.kind(), Kind::Query, "{attribute}: {refused}");
        assert_eq!(refused.to_string(), format!("Cannot select distinct encrypted attribute: {attribute}"));
    }

    let mut names: Vec<String> = found(&reader, vec![Query::distinct(), Query::select(["name"])])
        .await
        .iter()
        .map(|row| row.iter().find(|(k, _)| k == "name").map(|(_, v)| v.clone()).unwrap_or_default())
        .collect();
    names.sort();
    assert_eq!(names, ["ann", "bob"]);
    for queries in [vec![Query::distinct(), Query::select(["*"])], vec![Query::select(["secret"])]] {
        let mut secrets: Vec<String> = found(&reader, queries)
            .await
            .iter()
            .map(|row| row.iter().find(|(k, _)| k == "secret").map(|(_, v)| v.clone()).unwrap_or_default())
            .collect();
        secrets.sort();
        assert_eq!(secrets, ["blue", "red"]);
    }
}

/// A wildcard also selects the `$id` of the rows it covers, so no two of them are equal whatever their ciphertext:
/// a distinct read of `alias.*` is allowed, as one of `*` is, and decodes.
#[utopia_async::test]
async fn distinct_reads_a_bound_attribute_through_a_join_wildcard() {
    let (reader, writer) = databases().await;
    let mut twin = Document::default();
    for (key, value) in [("$id", "n3"), ("customerId", "c1"), ("secret", "notes|n3|one")] {
        twin.put(key, Value::from(value));
    }
    writer.create_document("notes", twin).await.unwrap();

    let queries = || vec![note(), Query::distinct(), Query::select(["name", "note.*"])];
    let mut rows: Vec<Vec<String>> = found(&reader, queries())
        .await
        .into_iter()
        .map(|row| {
            let value = |key: &str| row.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_default();
            vec![value("name"), value("note.$id"), value("note.secret")]
        })
        .collect();
    rows.sort();
    assert_eq!(rows, [["ann", "n1", "one"], ["ann", "n3", "one"], ["bob", "n2", "two"]]);
    assert_eq!(reader.count("customers", queries(), None).await.unwrap(), 3);
}

/// `count()` and `sum()` over distinct rows read the rows `find()` returns, so they refuse the selections it refuses,
/// also when validation is skipped (`testCountAndSumRefuseADistinctEncryptedSelection`).
#[utopia_async::test]
async fn count_and_sum_refuse_a_distinct_bound_selection() {
    let (reader, _writer) = databases().await;
    for (attribute, queries) in [
        ("secret", vec![Query::distinct(), Query::select(["rank", "secret"])]),
        ("note.secret", vec![note(), Query::distinct(), Query::select(["rank", "note.secret"])]),
    ] {
        let message = format!("Cannot select distinct encrypted attribute: {attribute}");
        let read = utopia_database::PermissionType::Read;
        let results = [
            ("count", reader.count("customers", queries.clone(), None).await.map(|_| ())),
            ("sum", reader.sum("customers", "rank", queries.clone(), None).await.map(|_| ())),
            (
                "unvalidated find",
                reader.skip_validation(reader.find("customers", queries.clone(), read)).await.map(|_| ()),
            ),
            (
                "unvalidated count",
                reader.skip_validation(reader.count("customers", queries.clone(), None)).await.map(|_| ()),
            ),
            (
                "unvalidated sum",
                reader.skip_validation(reader.sum("customers", "rank", queries, None)).await.map(|_| ()),
            ),
        ];
        let accepted: Vec<&str> =
            results.iter().filter(|(_, result)| result.is_ok()).map(|(method, _)| *method).collect();
        assert!(accepted.is_empty(), "{accepted:?} read distinct {attribute}");
        for (method, refused) in results {
            let refused = refused.unwrap_err();
            assert_eq!(refused.kind(), Kind::Query, "{method}: {refused}");
            assert_eq!(refused.to_string(), message, "{method}");
        }
    }

    let distinct = |attribute: &str| vec![Query::distinct(), Query::select([attribute])];
    assert_eq!(reader.count("customers", distinct("name"), None).await.unwrap(), 2);
    assert_eq!(reader.count("customers", distinct("*"), None).await.unwrap(), 2);
    assert_eq!(reader.count("customers", vec![Query::select(["secret"])], None).await.unwrap(), 2);
    let sum = reader.sum("customers", "rank", distinct("rank"), None).await.unwrap();
    assert_eq!(utopia_database::value::to_text(&sum), "3");
}

#[utopia_async::test]
async fn a_bound_attribute_selected_through_an_inner_join_decodes_in_its_row() {
    let (reader, _writer) = databases().await;
    let queries = vec![note(), Query::select(["name", "note.secret"]), Query::order_asc("name", None)];
    let rows = found(&reader, queries).await;
    let secrets: Vec<String> = rows
        .iter()
        .map(|row| row.iter().find(|(k, _)| k == "note.secret").map(|(_, v)| v.clone()).unwrap_or_default())
        .collect();
    assert_eq!(secrets, ["one", "two"]);
    assert!(rows.iter().all(|row| row.iter().all(|(k, _)| k != "note.$id")), "{rows:?}");
}

/// A join alias may hold a hyphen and take 63 characters, and the encrypted values selected through it still decode
/// with the joined `$id` (`testJoinDecodesEncryptedSelectionsUnderAnyJoinAlias`).
#[utopia_async::test]
async fn a_join_decodes_bound_selections_under_any_legal_alias() {
    let (reader, _writer) = databases().await;
    for alias in ["note-items".to_owned(), "n".repeat(63)] {
        let join = Query::join("notes", alias.as_str(), vec![Query::on("$id", "customerId", "=")]).unwrap();
        let secret = format!("{alias}.secret");
        let rows = found(&reader, vec![join, Query::select(["name", secret.as_str()])]).await;
        let mut secrets: Vec<String> =
            rows.iter().map(|row| row.iter().find(|(k, _)| *k == secret).unwrap().1.clone()).collect();
        secrets.sort();
        assert_eq!(secrets, ["one", "two"], "{alias}");
    }
}
