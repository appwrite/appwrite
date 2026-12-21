//! Groups and distinct values of an attribute whose stored value is bound to its row, as
//! Appwrite's `encrypt` binds a value to its collection and `$id` (appwrite-labs/cloud#9211):
//! the read carries each value's row id to the filter, hidden, and returns the same rows.

#![cfg(feature = "sqlite")]

use std::sync::Arc;

use async_trait::async_trait;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::{Filter, Hook};
use utopia_database::filter::Callback;
use utopia_database::hook::relationships::Relationships;
use utopia_database::{
    Adapter, Attribute, Authorization, Collection, Database, Document, Error, Kind, Query, Relationship, Value,
};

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
        ("customers", vec![Attribute::string("name", 64), bound("secret")]),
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
async fn groups_of_a_bound_attribute_decode_in_their_row() {
    let (reader, _writer) = databases().await;

    let queries = vec![Query::group_by(["secret"]), Query::count("*", "total")];
    let mut rows = reader.aggregate("customers", queries).await.unwrap();
    rows.sort_by_key(|row| text(row, "secret"));
    let mut shaped: Vec<Vec<String>> = rows.iter().map(keys).collect();
    shaped.iter_mut().for_each(|keys| keys.sort());
    assert_eq!(shaped, [["secret", "total"], ["secret", "total"]], "the row ids stay hidden");
    let groups: Vec<(String, String)> = rows.iter().map(|row| (text(row, "secret"), text(row, "total"))).collect();
    assert_eq!(groups, [("blue".to_owned(), "1".to_owned()), ("red".to_owned(), "1".to_owned())]);

    let queries = vec![note(), Query::group_by(["name", "note.secret"]), Query::count("*", "total")];
    let mut rows = reader.aggregate("customers", queries).await.unwrap();
    rows.sort_by_key(|row| text(row, "name"));
    let groups: Vec<(String, String)> = rows.iter().map(|row| (text(row, "name"), text(row, "note.secret"))).collect();
    assert_eq!(groups, [("ann".to_owned(), "one".to_owned()), ("bob".to_owned(), "two".to_owned())]);
    assert!(rows.iter().all(|row| keys(row).iter().all(|k| !k.starts_with("__id"))), "{rows:?}");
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

fn pairs(rows: &[&[(&str, &str)]]) -> Vec<Vec<(String, String)>> {
    rows.iter().map(|row| row.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()).collect()
}

#[utopia_async::test]
async fn distinct_values_of_a_bound_attribute_decode_in_their_row() {
    let (reader, _writer) = databases().await;

    // Each row names its collection, as a distinct row of plain attributes does
    let queries = vec![Query::select(["name", "secret"]), Query::distinct(), Query::order_asc("name", None)];
    let mut rows = found(&reader, queries).await;
    rows.iter_mut().for_each(|row| row.sort());
    assert_eq!(
        rows,
        pairs(&[
            &[("$collection", "customers"), ("name", "ann"), ("secret", "red")],
            &[("$collection", "customers"), ("name", "bob"), ("secret", "blue")]
        ])
    );

    let queries = vec![Query::select(["$id", "secret"]), Query::distinct(), Query::order_asc("$id", None)];
    let mut rows = found(&reader, queries).await;
    rows.iter_mut().for_each(|row| row.sort());
    assert_eq!(
        rows,
        pairs(&[
            &[("$collection", "customers"), ("$id", "c1"), ("secret", "red")],
            &[("$collection", "customers"), ("$id", "c2"), ("secret", "blue")]
        ])
    );

    let queries = vec![note(), Query::select(["name", "note.secret"]), Query::distinct()];
    let mut rows = found(&reader, queries).await;
    rows.iter_mut().for_each(|row| row.sort());
    rows.sort();
    assert_eq!(
        rows,
        pairs(&[
            &[("$collection", "customers"), ("name", "ann"), ("note.secret", "one")],
            &[("$collection", "customers"), ("name", "bob"), ("note.secret", "two")]
        ])
    );
}

/// A distinct row grouped for its encrypted value names its collection, so it pages the read as its cursor
/// (`testADistinctEncryptedRowPagesTheReadAsItsCursor`).
#[utopia_async::test]
async fn a_distinct_bound_row_pages_the_read_as_its_cursor() {
    let (reader, _writer) = databases().await;
    let queries = vec![
        Query::distinct(),
        Query::select(["$id", "secret"]),
        Query::order_asc("$id", None),
        Query::order_asc("secret", None),
    ];
    let mut first_page = queries.clone();
    first_page.push(Query::limit(1));
    let first = reader.find("customers", first_page, utopia_database::PermissionType::Read).await.unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].collection(), "customers");

    let mut rest = queries;
    rest.push(Query::cursor_after(&first[0]));
    let rest = reader.find("customers", rest, utopia_database::PermissionType::Read).await.unwrap();
    let rows: Vec<(String, String)> =
        rest.iter().map(|d| (d.id().to_owned(), text(&d.array_copy(), "secret"))).collect();
    assert_eq!(rows, [("c2".to_owned(), "blue".to_owned())]);
}

/// A distinct read grouped for its encrypted selection still populates the related document it selects a path of
/// (`testADistinctEncryptedReadPopulatesTheRelatedDocumentItSelects`).
#[utopia_async::test]
async fn a_distinct_bound_read_populates_the_related_document_it_selects() {
    let (reader, writer) = databases().await;
    for database in [&reader, &writer] {
        database.add_hook(Hook::Relationships(Arc::new(Relationships::new(true)))).unwrap();
    }
    let profiles = Collection::create(
        "profiles",
        "profiles",
        vec![Attribute::string("label", 64)],
        vec![],
        None,
        false,
        Default::default(),
    )
    .unwrap();
    reader.create_collection(profiles).await.unwrap();
    reader
        .create_relationship("customers", Relationship::one_to_one("profiles").key("profile").two_way_key("customer"))
        .await
        .unwrap();
    for (id, customer) in [("pa", "c1"), ("pb", "c2")] {
        let mut profile = Document::default();
        profile.put("$id", Value::from(id));
        profile.put("label", Value::from(format!("label-{customer}").as_str()));
        writer.create_document("profiles", profile).await.unwrap();
        let mut patch = Document::default();
        patch.put("profile", Value::from(id));
        writer.update_documents("customers", patch, vec![Query::equal("$id", [customer])], 100, None).await.unwrap();
    }

    let queries = vec![Query::distinct(), Query::select(["secret", "profile.label"])];
    let rows = reader.find("customers", queries, utopia_database::PermissionType::Read).await.unwrap();
    let mut read: Vec<(String, String)> = rows
        .iter()
        .map(|row| {
            let profile = row.document("profile").map(|p| text(&p.array_copy(), "label")).unwrap_or_default();
            (text(&row.array_copy(), "secret"), profile)
        })
        .collect();
    read.sort();
    assert_eq!(read, [("blue".to_owned(), "label-c2".to_owned()), ("red".to_owned(), "label-c1".to_owned())]);
}

/// A wildcard selects the `$id` of what it covers, so a distinct read with one decodes without grouping; one that
/// still needs grouping cannot group by a wildcard, and says so
/// (`testADistinctEncryptedReadWithAWildcardDecodesWithTheIdsItSelects`).
#[utopia_async::test]
async fn a_distinct_bound_read_with_a_wildcard_decodes_with_the_ids_it_selects() {
    let (reader, _writer) = databases().await;
    let mut secrets: Vec<String> = reader
        .find(
            "customers",
            vec![Query::distinct(), Query::select(["*", "secret"])],
            utopia_database::PermissionType::Read,
        )
        .await
        .unwrap()
        .iter()
        .map(|row| text(&row.array_copy(), "secret"))
        .collect();
    secrets.sort();
    assert_eq!(secrets, ["blue", "red"]);

    let queries = vec![note(), Query::distinct(), Query::select(["*", "note.secret"])];
    let mut secrets: Vec<String> = found(&reader, queries)
        .await
        .iter()
        .map(|row| row.iter().find(|(k, _)| k == "note.secret").map(|(_, v)| v.clone()).unwrap_or_default())
        .collect();
    secrets.sort();
    assert_eq!(secrets, ["one", "two"]);

    let queries = vec![note(), Query::distinct(), Query::select(["secret", "note.*"])];
    let refused = reader.find("customers", queries, utopia_database::PermissionType::Read).await.unwrap_err();
    assert_eq!(refused.kind(), Kind::Query, "{refused}");
    assert!(refused.to_string().contains("wildcard"), "{refused}");
}

/// An attribute named as a hidden `$id` column is refused next to an encrypted group, whose value would be taken
/// for the `$id` (`testAnAttributeNamedAsAHiddenIdIsRefusedNextToAnEncryptedGroup`).
#[utopia_async::test]
async fn an_attribute_named_as_a_hidden_id_is_refused_next_to_a_bound_group() {
    let (reader, writer) = databases().await;
    let hidden = Collection::create(
        "hidden",
        "hidden",
        vec![bound("secret"), Attribute::string("__id", 64)],
        vec![],
        None,
        false,
        Default::default(),
    )
    .unwrap();
    reader.create_collection(hidden).await.unwrap();
    for id in ["a", "b"] {
        let mut document = Document::default();
        document.put("$id", Value::from(id));
        document.put("secret", Value::from(format!("hidden|{id}|secret-{id}").as_str()));
        document.put("__id", Value::from(format!("group-{id}").as_str()));
        writer.create_document("hidden", document).await.unwrap();
    }

    let refused = reader
        .aggregate("hidden", vec![Query::count("*", "total"), Query::group_by(["__id", "secret"])])
        .await
        .unwrap_err();
    assert_eq!(refused.kind(), Kind::Query, "{refused}");
    assert!(refused.to_string().contains("hidden"), "aggregate: {refused}");
    let refused = reader
        .find(
            "hidden",
            vec![Query::distinct(), Query::select(["__id", "secret"])],
            utopia_database::PermissionType::Read,
        )
        .await
        .unwrap_err();
    assert_eq!(refused.kind(), Kind::Query, "{refused}");
    assert!(refused.to_string().contains("hidden"), "distinct: {refused}");

    // Without an encrypted value there is no hidden $id to collide with
    let rows = reader.aggregate("hidden", vec![Query::count("*", "total"), Query::group_by(["__id"])]).await.unwrap();
    assert_eq!(rows.len(), 2);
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

/// Hansi on #17511: a join alias may hold a hyphen and take 63 characters, and its hidden row id
/// still reads.
#[utopia_async::test]
async fn groups_of_a_join_under_any_legal_alias_decode_in_their_row() {
    let (reader, _writer) = databases().await;
    for alias in ["note-items".to_owned(), "n".repeat(63)] {
        let join = Query::join("notes", alias.as_str(), vec![Query::on("$id", "customerId", "=")]).unwrap();
        let group = format!("{alias}.secret");
        let queries = vec![join.clone(), Query::group_by([group.as_str()]), Query::count("*", "total")];
        let mut rows = reader.aggregate("customers", queries).await.unwrap();
        rows.sort_by_key(|row| text(row, &group));
        let groups: Vec<String> = rows.iter().map(|row| text(row, &group)).collect();
        assert_eq!(groups, ["one", "two"], "{alias}");

        let queries = vec![join, Query::select(["name", group.as_str()]), Query::distinct()];
        let mut rows = found(&reader, queries).await;
        rows.sort();
        let secrets: Vec<String> =
            rows.iter().map(|row| row.iter().find(|(k, _)| *k == group).unwrap().1.clone()).collect();
        assert_eq!(secrets, ["one", "two"], "{alias}");
    }
}
