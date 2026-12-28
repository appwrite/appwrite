//! Groups and distinct rows of an attribute whose stored value is bound to its row, as Appwrite's
//! `encrypt` binds a value to its collection and `$id`: each decodes with the `$id` of the row it was
//! read from, which the read selects and does not return.

#![cfg(feature = "sqlite")]

use std::sync::Arc;

use async_trait::async_trait;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::Filter;
use utopia_database::filter::Callback;
use utopia_database::{
    Adapter, Attribute, Authorization, Collection, Database, Document, Error, Kind, PermissionType, Query, Value,
};

/// Attributes and their values.
type Pairs = &'static [(&'static str, &'static str)];

/// A stand-in for `encrypt`: the stored value is `<collection>|<$id>|<plain>`, and reads only in the
/// row it was stored for.
struct Bound;

#[async_trait]
impl Filter for Bound {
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
        document: &Document,
        _: &Database,
        _: &str,
        collection: &str,
    ) -> utopia_database::Result<Value> {
        if matches!(value, Value::Null) {
            return Ok(value);
        }
        let stored = utopia_database::value::to_text(&value);
        let prefix = format!("{}|{}|", collection, document.id());
        match stored.strip_prefix(&prefix) {
            Some(plain) if !document.id().is_empty() => Ok(Value::from(plain)),
            _ => Err(Error::new(Kind::Runtime, format!("'{stored}' is not bound to '{prefix}'"))),
        }
    }

    fn signature(&self) -> String {
        "encrypted-groups".to_owned()
    }
}

fn cache() -> Arc<utopia_cache::Cache> {
    Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)))
}

fn encrypted(key: &str) -> Attribute {
    let mut attribute = Attribute::string(key, 128);
    attribute.filters.push("encrypt".to_owned());
    attribute
}

fn encrypted_list(key: &str) -> Attribute {
    let mut attribute = encrypted(key);
    attribute.array = true;
    attribute
}

/// A reader whose `encrypt` is [`Bound`], over two customers with a secret, two without that share a
/// name, and the notes of the first two.
async fn reader() -> Database {
    Database::add_filter("encrypt", Arc::new(Bound));
    let adapter: Arc<dyn Adapter> = Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap());
    let reader = Database::new(adapter.clone(), cache());
    let writer = Database::with_filters(adapter, cache(), vec![Arc::new(Callback::new("encrypt", Ok, Ok))]).unwrap();
    for database in [&reader, &writer] {
        let authorization = Authorization::new(true);
        authorization.disable();
        database.set_authorization(Arc::new(authorization));
        database.set_database("appwrite");
        database.set_namespace("test");
    }
    reader.create(None).await.unwrap();
    for (id, attributes) in [
        ("customers", vec![Attribute::string("name", 64), encrypted("secret")]),
        (
            "notes",
            vec![Attribute::string("customerId", 64), encrypted("secret"), encrypted("body"), encrypted_list("tags")],
        ),
    ] {
        let collection = Collection::create(id, id, attributes, vec![], None, false, Default::default()).unwrap();
        reader.create_collection(collection).await.unwrap();
    }
    let rows: [(&str, &str, Pairs); 7] = [
        ("customers", "c1", &[("name", "ann"), ("secret", "customers|c1|red")]),
        ("customers", "c2", &[("name", "bob"), ("secret", "customers|c2|red")]),
        ("customers", "c3", &[("name", "eve")]),
        ("customers", "c4", &[("name", "eve")]),
        ("notes", "n1", &[("customerId", "c1"), ("secret", "notes|n1|one"), ("body", "notes|n1|first")]),
        ("notes", "n2", &[("customerId", "c2"), ("secret", "notes|n2|two"), ("body", "notes|n2|second")]),
        ("notes", "n3", &[("customerId", "gone"), ("secret", "notes|n3|three"), ("body", "notes|n3|third")]),
    ];
    for (collection, id, pairs) in rows {
        let mut document = Document::default();
        document.put("$id", Value::from(id));
        for (key, value) in pairs {
            document.put(*key, Value::from(*value));
        }
        writer.create_document(collection, document).await.unwrap();
    }
    reader
}

/// A row as `key=value` pairs in key order; a null is `key=`.
fn pairs(row: &utopia_database::Array) -> String {
    let mut pairs: Vec<String> = row
        .iter()
        .map(|(key, value)| {
            let key = match key {
                php_std::types::KeyRef::Int(i) => i.to_string(),
                php_std::types::KeyRef::Str(s) => String::from_utf8_lossy(s).into_owned(),
            };
            format!("{key}={}", utopia_database::value::to_text(value))
        })
        .filter(|pair| !pair.starts_with("$collection="))
        .collect();
    pairs.sort();
    pairs.join(" ")
}

/// The rows of an aggregation, sorted.
async fn groups(queries: Vec<Query>) -> Vec<String> {
    let rows = reader().await.aggregate("customers", queries).await.unwrap();
    let mut rows: Vec<String> = rows.iter().map(pairs).collect();
    rows.sort();
    rows
}

/// The rows of a `find()`, sorted.
async fn found(queries: Vec<Query>) -> Vec<String> {
    let rows = reader().await.find("customers", queries, PermissionType::Read).await.unwrap();
    let mut rows: Vec<String> = rows.iter().map(|row| pairs(&row.array_copy())).collect();
    rows.sort();
    rows
}

fn on() -> Vec<Query> {
    vec![Query::on("$id", "customerId", "=")]
}

#[utopia_async::test]
async fn a_group_decodes_with_the_row_it_was_read_from() {
    // Equal values are stored apart, so each is a group of its own; the rows without one share a group.
    let rows = groups(vec![Query::count("*", "total"), Query::group_by(["secret"])]).await;
    assert_eq!(rows, ["secret= total=2", "secret=red total=1", "secret=red total=1"]);
    let rows = groups(vec![Query::group_by(["name", "secret"])]).await;
    assert_eq!(rows, ["name=ann secret=red", "name=bob secret=red", "name=eve secret="]);
    let rows = groups(vec![Query::distinct(), Query::count("*", "total"), Query::group_by(["name", "secret"])]).await;
    assert_eq!(rows, ["name=ann secret=red total=1", "name=bob secret=red total=1", "name=eve secret= total=2"]);
}

#[utopia_async::test]
async fn a_joined_group_decodes_with_the_row_of_its_own_collection() {
    let note = || Query::join("notes", "note", on()).unwrap();
    let rows = groups(vec![note(), Query::group_by(["note.secret", "note.body"])]).await;
    assert_eq!(rows, ["note.body=first note.secret=one", "note.body=second note.secret=two"]);
    let rows = groups(vec![note(), Query::group_by(["secret", "note.secret"])]).await;
    assert_eq!(rows, ["note.secret=one secret=red", "note.secret=two secret=red"]);
    // Named bare, as only the join declares it.
    let rows = groups(vec![note(), Query::count("*", "total"), Query::group_by(["body"])]).await;
    assert_eq!(rows, ["note.body=first total=1", "note.body=second total=1"]);
}

#[utopia_async::test]
async fn a_group_over_a_full_outer_join_decodes() {
    let note = Query::full_outer_join("notes", "note", on()).unwrap();
    let rows = groups(vec![note, Query::group_by(["name", "secret", "note.secret"])]).await;
    assert_eq!(
        rows,
        [
            "name= note.secret=three secret=",
            "name=ann note.secret=one secret=red",
            "name=bob note.secret=two secret=red",
            "name=eve note.secret= secret=",
        ]
    );
}

#[utopia_async::test]
async fn a_distinct_row_decodes_with_the_row_it_was_read_from() {
    let rows = found(vec![Query::distinct(), Query::select(["secret"])]).await;
    assert_eq!(rows, ["secret=", "secret=red", "secret=red"]);
    // The id is no part of what is distinct: `eve` twice without a secret is one row.
    let rows = found(vec![Query::distinct(), Query::select(["name", "secret"])]).await;
    assert_eq!(rows, ["name=ann secret=red", "name=bob secret=red", "name=eve secret="]);
    let rows = found(vec![
        Query::distinct(),
        Query::select(["name", "secret"]),
        Query::order_desc("name", None),
        Query::limit(2),
    ])
    .await;
    assert_eq!(rows, ["name=bob secret=red", "name=eve secret="]);
}

#[utopia_async::test]
async fn a_joined_distinct_row_decodes() {
    let note =
        |join: fn(&str, &str, Vec<Query>) -> utopia_database::Result<Query>| join("notes", "note", on()).unwrap();
    let select = || Query::select(["name", "note.secret"]);
    let inner = |c: &str, a: &str, q: Vec<Query>| Query::join(c, a, q);
    let rows = found(vec![note(inner), Query::distinct(), select()]).await;
    assert_eq!(rows, ["name=ann note.secret=one", "name=bob note.secret=two"]);
    let full = |c: &str, a: &str, q: Vec<Query>| Query::full_outer_join(c, a, q);
    let rows = found(vec![note(full), Query::distinct(), select()]).await;
    assert_eq!(
        rows,
        ["name= note.secret=three", "name=ann note.secret=one", "name=bob note.secret=two", "name=eve note.secret="]
    );
}

#[utopia_async::test]
async fn a_distinct_wildcard_carries_the_joined_ids() {
    let note = Query::join("notes", "note", on()).unwrap();
    let rows = found(vec![note, Query::distinct(), Query::select(["*", "note.secret"])]).await;
    let read = |row: &String| row.contains("note.secret=one") || row.contains("note.secret=two");
    assert!(rows.len() == 2 && rows.iter().all(|row| read(row) && !row.contains("$id:")), "{rows:?}");
}

/// The joined rows without a value are one distinct row, whichever half of the join reads them.
#[utopia_async::test]
async fn distinct_rows_without_a_value_stay_one_across_a_full_outer_join() {
    let reader = reader().await;
    for (id, customer) in [("n4", "c3"), ("n5", "gone")] {
        let mut document = Document::default();
        document.put("$id", Value::from(id));
        document.put("customerId", Value::from(customer));
        document.put("tags", Value::Array(utopia_database::Array::new()));
        reader.create_document("notes", document).await.unwrap();
    }
    let queries = vec![
        Query::full_outer_join("notes", "note", on()).unwrap(),
        Query::distinct(),
        Query::select(["note.tags"]),
        Query::equal("note.$id", ["n4", "n5"]),
    ];
    let rows = reader.find("customers", queries, PermissionType::Read).await.unwrap();
    assert_eq!(rows.len(), 1, "{:?}", rows.iter().map(|row| pairs(&row.array_copy())).collect::<Vec<_>>());
}
