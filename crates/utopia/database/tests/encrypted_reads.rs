//! Reads of an attribute stored encrypted. Each value has a random IV of its own, so the stored
//! values can't be compared or summed: an aggregate but `count`, a `groupBy` and a distinct read of
//! one are refused. Every other read decodes it, through inner and outer joins too.

#![cfg(feature = "sqlite")]

use std::sync::Arc;

use async_trait::async_trait;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::Filter;
use utopia_database::filter::Callback;
use utopia_database::{Adapter, Attribute, Authorization, Collection, Database, Document, Error, Kind, Query, Value};

/// A stand-in for `encrypt`, registered under its name: the stored value is `<collection>:<iv>|<plain>`, and reads only
/// as a value of that collection, a join's own for its values.
struct Sealed;

#[async_trait]
impl Filter for Sealed {
    async fn encode(
        &self,
        value: Value,
        _: &Document,
        _: &Database,
        _: &str,
        _: &str,
    ) -> utopia_database::Result<Value> {
        Ok(value)
    }

    async fn decode(
        &self,
        value: Value,
        _: &Document,
        _: &Database,
        _: &str,
        collection: &str,
    ) -> utopia_database::Result<Value> {
        let stored = utopia_database::value::to_text(&value);
        match stored.strip_prefix(&format!("{collection}:")).and_then(|sealed| sealed.split_once('|')) {
            Some((_, plain)) => Ok(Value::from(plain)),
            None => Err(Error::new(Kind::Runtime, format!("'{stored}' is not encrypted for '{collection}'"))),
        }
    }

    fn signature(&self) -> String {
        "sealed:sealed".to_owned()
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

fn encrypted(key: &str) -> Attribute {
    let mut attribute = Attribute::string(key, 128);
    attribute.filters.push("encrypt".to_owned());
    attribute
}

/// A reader whose `encrypt` is [`Sealed`], and a writer on the same tables that stores values as
/// given.
async fn databases() -> (Database, Database) {
    Database::add_filter("encrypt", Arc::new(Sealed));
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
        ("customers", vec![Attribute::string("name", 64), Attribute::integer("rank"), encrypted("secret")]),
        (
            "notes",
            vec![Attribute::string("customerId", 64), encrypted("secret"), Attribute::string("tags", 64).array(true)],
        ),
    ] {
        let collection = Collection::create(id, id, attributes, vec![], None, false, Default::default()).unwrap();
        reader.create_collection(collection).await.unwrap();
    }
    for (collection, id, pairs) in [
        ("customers", "c1", [("name", "ann"), ("secret", "customers:iv-c1|red")]),
        ("customers", "c2", [("name", "bob"), ("secret", "customers:iv-c2|blue")]),
        ("notes", "n1", [("customerId", "c1"), ("secret", "notes:iv-n1|one")]),
        ("notes", "n2", [("customerId", "c2"), ("secret", "notes:iv-n2|two")]),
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

/// The text of a column of a decoded row, `None` when the row does not have it.
fn value<'a>(row: &'a [(String, String)], key: &str) -> Option<&'a str> {
    row.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str())
}

#[utopia_async::test]
async fn an_encrypted_attribute_is_not_aggregated_but_counted() {
    let (reader, _writer) = databases().await;
    for (attribute, queries) in [
        ("secret", vec![Query::min("secret", "value")]),
        ("secret", vec![Query::max("secret", "value")]),
        ("secret", vec![Query::sum("secret", "value")]),
        ("secret", vec![Query::avg("secret", "value")]),
        ("secret", vec![Query::count_distinct("secret", "value")]),
        ("note.secret", vec![note(), Query::max("note.secret", "value")]),
    ] {
        let refused = reader.aggregate("customers", queries).await.unwrap_err();
        assert_eq!(refused.kind(), Kind::Query, "{attribute}: {refused}");
        assert_eq!(refused.to_string(), format!("Invalid query: Cannot aggregate encrypted attribute: {attribute}"));
    }
    let refused = reader.sum("customers", "secret", vec![], None).await.unwrap_err();
    assert_eq!(refused.to_string(), "Invalid query: Cannot aggregate encrypted attribute: secret");

    for queries in [
        vec![Query::count("secret", "value")],
        vec![note(), Query::count("note.secret", "value")],
        vec![Query::max("rank", "value")],
    ] {
        let rows = reader.aggregate("customers", queries).await.unwrap();
        assert_eq!(text(&rows[0], "value"), "2");
    }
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

/// A group of an encrypted attribute would be a group of its document: its values are stored with a random IV.
#[utopia_async::test]
async fn group_by_refuses_an_encrypted_attribute() {
    let (reader, writer) = databases().await;
    let codes = Collection::create(
        "codes",
        "codes",
        vec![Attribute::string("customerId", 64), encrypted("code")],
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
    code.put("code", Value::from("codes:iv-k1|x"));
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

/// A distinct read compares stored values, and an encrypted value is stored with a random IV.
#[utopia_async::test]
async fn distinct_refuses_an_encrypted_selection() {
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

/// A select names a joined attribute by its alias alone, so a bare name only the join declares is unknown, encrypted or
/// not, as in PHP.
#[utopia_async::test]
async fn distinct_does_not_resolve_a_bare_name_to_a_join() {
    let (reader, _writer) = databases().await;
    let attributes = vec![Attribute::string("customerId", 64), encrypted("code")];
    let codes = Collection::create("codes", "codes", attributes, vec![], None, false, Default::default()).unwrap();
    reader.create_collection(codes).await.unwrap();
    let join = Query::join("codes", "k", vec![Query::on("$id", "customerId", "=")]).unwrap();
    let queries = vec![join, Query::distinct(), Query::select(["code"])];

    let read = utopia_database::PermissionType::Read;
    let refused = reader.find("customers", queries.clone(), read).await.unwrap_err();
    assert_eq!(refused.to_string(), "Invalid query: Attribute not found in schema: code");
    let refused = reader.skip_validation(reader.find("customers", queries, read)).await.unwrap_err();
    assert_eq!(refused.to_string(), "Cannot select attributes: code");
}

/// A wildcard also selects the `$id` of the rows it covers, so no two of them are equal whatever their ciphertext:
/// a distinct read of `alias.*` is allowed, as one of `*` is, and decodes.
#[utopia_async::test]
async fn distinct_reads_an_encrypted_attribute_through_a_join_wildcard() {
    let (reader, writer) = databases().await;
    let mut twin = Document::default();
    for (key, value) in [("$id", "n3"), ("customerId", "c1"), ("secret", "notes:iv-n3|one")] {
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
/// also when validation is skipped.
#[utopia_async::test]
async fn count_and_sum_refuse_a_distinct_encrypted_selection() {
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
async fn an_encrypted_attribute_selected_through_an_inner_join_decodes() {
    let (reader, _writer) = databases().await;
    let queries = vec![note(), Query::select(["name", "note.secret"]), Query::order_asc("name", None)];
    let rows = found(&reader, queries).await;
    let secrets: Vec<&str> = rows.iter().map(|row| value(row, "note.secret").unwrap()).collect();
    assert_eq!(secrets, ["one", "two"]);
    assert!(rows.iter().all(|row| value(row, "note.$id").is_none()), "{rows:?}");
}

/// The joined `$id` an outer join reads tells an unmatched row, whose values stay null, from a matched one, whose
/// values are decoded: a list nothing was stored in is empty. The `$id` is not returned.
#[utopia_async::test]
async fn an_outer_join_tells_unmatched_rows_of_an_encrypted_selection_apart() {
    let (reader, writer) = databases().await;
    let mut lone = Document::default();
    for (key, value) in [("$id", "c3"), ("name", "cat"), ("secret", "customers:iv-c3|green")] {
        lone.put(key, Value::from(value));
    }
    lone.put("rank", Value::Int(3));
    writer.create_document("customers", lone).await.unwrap();

    let join = Query::left_join("notes", "note", vec![Query::on("$id", "customerId", "=")]).unwrap();
    let queries = vec![join, Query::select(["name", "note.secret", "note.tags"]), Query::order_asc("name", None)];
    let documents = reader.find("customers", queries, utopia_database::PermissionType::Read).await.unwrap();
    let rows: Vec<[Value; 3]> = documents
        .iter()
        .map(|document| {
            let read = |key: &str| document.get(key).cloned().unwrap_or(Value::Null);
            assert!(document.get("note.$id").is_none(), "{document:?}");
            [read("name"), read("note.secret"), read("note.tags")]
        })
        .collect();
    let empty = Value::Array(Default::default());
    let expected = [
        [Value::from("ann"), Value::from("one"), empty.clone()],
        [Value::from("bob"), Value::from("two"), empty],
        [Value::from("cat"), Value::Null, Value::Null],
    ];
    assert_eq!(rows, expected);
}

/// How [`Upserting`] writes to `customers` when it decodes.
#[derive(Clone, Copy, Debug)]
enum Upsert {
    Nothing,
    One,
    Many,
}

struct Upserting(Upsert);

#[async_trait]
impl Filter for Upserting {
    async fn encode(&self, _: Value, _: &Document, _: &Database, _: &str, _: &str) -> utopia_database::Result<Value> {
        Ok(Value::Null)
    }

    async fn decode(
        &self,
        _: Value,
        _: &Document,
        database: &Database,
        _: &str,
        _: &str,
    ) -> utopia_database::Result<Value> {
        let mut customer = Document::default();
        customer.put("$id", Value::from("c1"));
        customer.put("name", Value::from("changed"));
        match self.0 {
            Upsert::Nothing => {}
            Upsert::One => drop(database.upsert_document("customers", customer).await?),
            Upsert::Many => drop(database.upsert_documents("customers", vec![customer], 100, None, None).await?),
        }
        Ok(Value::Null)
    }

    fn signature(&self) -> String {
        "upserting:upserting".to_owned()
    }

    fn populates(&self) -> bool {
        true
    }
}

#[utopia_async::test]
async fn a_filter_cannot_upsert_into_a_collection_with_encrypted_attributes() {
    let (reader, _writer) = databases().await;
    Database::add_filter("upserting", Arc::new(Upserting(Upsert::Nothing)));
    let mut attribute = Attribute::string("customer", 64);
    attribute.filters.push("upserting".to_owned());
    let audits = Collection::create("audits", "audits", vec![attribute], vec![], None, false, Default::default());
    reader.create_collection(audits.unwrap()).await.unwrap();
    let mut audit = Document::default();
    audit.put("$id", Value::from("a1"));
    reader.create_document("audits", audit).await.unwrap();

    for upsert in [Upsert::One, Upsert::Many] {
        Database::add_filter("upserting", Arc::new(Upserting(upsert)));
        let refused = reader.get_document("audits", "a1", vec![], false).await.unwrap_err();
        assert_eq!(refused.kind(), Kind::Database, "{upsert:?}: {refused}");
        assert_eq!(
            refused.to_string(),
            "Cannot write to collection \"customers\" while a filter decodes a document: attribute \"secret\" is encrypted. Write after the read has returned."
        );
        let customer = reader.get_document("customers", "c1", vec![], false).await.unwrap();
        assert_eq!(customer.get("name"), Some(&Value::from("ann")));
    }
}
