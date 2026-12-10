//! PHP: `Indexes\CreateIndexesTest`, `Indexes\CreateReturnsStoredTest`,
//! the Memory case of `Indexes\UniqueIndexOverDuplicatesTest`, the Memory
//! cases of `Indexes\IndexSchemaReconciliationTest`, the Memory cases of
//! `Indexes\ShrinkTest` that watch or fail the engine (the shared-table
//! ones on Memory itself, reading what it holds), and Memory's
//! `getSharedIndexes()`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use utopia_query::OrderDirection;

use super::super::{
    PEOPLE, assert_no_index_event, heard_people, listen_past_the_indexes, people, people_definition, relate_people,
    shrunk, strings,
};
use super::relationships::engine_indexes;
use super::{attribute_keys, index_keys, memory};
use crate::adapter::Adapter;
use crate::adapter::memory::Memory;
use crate::attribute::Attribute;
use crate::collection::Collection;
use crate::database::testing::{Call, Reply, block_on};
use crate::database::testing_intercepted::Intercepted;
use crate::database::{Database, METADATA};
use crate::document::{self, Document};
use crate::error::{Error, Kind};
use crate::event::Event;
use crate::index::Index;
use crate::permission::Permission;
use crate::relationship::{self, Relationship};
use crate::role::Role;
use crate::value::{Array, Str, Value};

fn key(name: &str, attributes: &[&str]) -> Index {
    Index::key(name, attributes.iter().copied(), Vec::new(), Vec::new()).unwrap()
}

fn unique(name: &str, attributes: &[&str]) -> Index {
    Index::unique(name, attributes.iter().copied(), Vec::new(), Vec::new()).unwrap()
}

fn s(v: &str) -> Value {
    Value::Str(Str::from(v))
}

async fn users() -> (Arc<Intercepted>, Database) {
    let (adapter, db) = memory().await;
    let any = Role::any();
    let users = Collection::create(
        "users",
        "",
        vec![Attribute::string("email", 128), Attribute::string("name", 64)],
        Vec::new(),
        Some(vec![Permission::create(&any), Permission::read(&any)]),
        false,
        Array::new(),
    )
    .unwrap();
    db.create_collection(users).await.unwrap();
    (adapter, db)
}

async fn create_user(db: &Database, id: &str, email: &str) -> crate::error::Result<Document> {
    let mut user = Document::empty();
    user.set(document::ID, s(id)).unwrap();
    user.set("email", s(email)).unwrap();
    user.set("name", s(id)).unwrap();
    db.create_document("users", user).await
}

async fn assert_no_indexes(db: &Database) {
    assert!(index_keys(db, "users").await.is_empty());
    create_user(db, "one", "same@example.com").await.unwrap();
    create_user(db, "two", "same@example.com").await.unwrap();
    assert_eq!(db.count("users", Vec::new(), None).await.unwrap(), 2);
}

#[test]
fn creates_every_index_and_returns_them_as_stored() {
    block_on(async {
        let (_, db) = users().await;
        let created = db
            .create_indexes(
                "users",
                vec![
                    unique("by_email", &["email"]),
                    Index::key("by_name", ["name"], vec![Some(64)], Vec::new()).unwrap(),
                ],
            )
            .await
            .unwrap();
        assert_eq!(created.iter().map(|i| i.key.as_str()).collect::<Vec<_>>(), ["by_email", "by_name"]);
        assert_eq!(created[1].lengths, vec![None]);
        assert_eq!(db.get_collection("users").await.unwrap().indexes().unwrap(), created.as_slice());
        create_user(&db, "one", "same@example.com").await.unwrap();
        assert!(create_user(&db, "two", "same@example.com").await.unwrap_err().is_a(Kind::Duplicate));
    });
}

#[test]
fn an_empty_list_creates_nothing() {
    block_on(async {
        let (_, db) = users().await;
        assert!(db.create_indexes("users", Vec::new()).await.unwrap().is_empty());
        assert!(index_keys(&db, "users").await.is_empty());
    });
}

#[test]
fn an_invalid_index_creates_none() {
    block_on(async {
        let (_, db) = users().await;
        let error =
            db.create_indexes("users", vec![unique("by_email", &["email"]), key("by_missing", &["missing"])]).await;
        let error = error.unwrap_err();
        assert_eq!((error.kind(), error.message()), (Kind::Index, "Invalid index attribute \"missing\" not found"));
        assert_no_indexes(&db).await;
    });
}

#[test]
fn keys_repeated_in_the_batch_create_none() {
    block_on(async {
        let (_, db) = users().await;
        let error = db.create_indexes("users", vec![unique("by_email", &["email"]), key("BY_EMAIL", &["name"])]).await;
        assert!(error.unwrap_err().is_a(Kind::Duplicate));
        assert_no_indexes(&db).await;
    });
}

#[test]
fn a_batch_over_the_index_limit_creates_none() {
    block_on(async {
        let (_, db) = users().await;
        let indexes = (0..65).map(|p| key(&format!("by_name_{p}"), &["name"])).collect();
        assert!(db.create_indexes("users", indexes).await.unwrap_err().is_a(Kind::Limit));
        assert_no_indexes(&db).await;
    });
}

#[test]
fn an_engine_failure_part_way_drops_the_indexes_already_created() {
    block_on(async {
        let (adapter, db) = users().await;
        adapter.on(|call| {
            matches!(call, Call::CreateIndex { index, .. } if index.key == "broken")
                .then(|| Reply::Error(Error::database("Engine refused the index")))
        });
        let error = db.create_indexes("users", vec![unique("by_email", &["email"]), key("broken", &["name"])]).await;
        assert_eq!(error.unwrap_err().message(), "Engine refused the index");
        adapter.off();
        assert_no_indexes(&db).await;
    });
}

async fn books() -> (Arc<Intercepted>, Database) {
    let (adapter, db) = memory().await;
    let books = Collection::create(
        "books",
        "",
        vec![Attribute::string("title", 64), Attribute::string("isbn", 32)],
        Vec::new(),
        None,
        true,
        Array::new(),
    )
    .unwrap();
    db.create_collection(books).await.unwrap();
    (adapter, db)
}

#[test]
fn create_index_returns_the_stored_model() {
    block_on(async {
        let (_, db) = books().await;
        let created = db
            .create_index(
                "books",
                Index::key("by_title", ["title"], vec![Some(64)], vec![Some(OrderDirection::Desc)]).unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.lengths, vec![None]);
        assert_eq!(created.orders, vec![Some(OrderDirection::Desc)]);
        assert_eq!(db.get_collection("books").await.unwrap().indexes().unwrap(), [created]);
    });
}

#[test]
fn create_index_refuses_a_key_differing_only_in_case_and_an_index_without_attributes() {
    block_on(async {
        let (_, db) = books().await;
        db.create_index("books", key("by_title", &["title"])).await.unwrap();
        assert!(db.create_index("books", key("BY_TITLE", &["title"])).await.unwrap_err().is_a(Kind::Duplicate));
        let error = db.create_index("books", key("empty", &[])).await.unwrap_err();
        assert_eq!(error.message(), "Missing attributes");
    });
}

#[test]
fn rename_and_delete_index_update_the_metadata() {
    block_on(async {
        let (_, db) = books().await;
        db.create_index("books", key("by_title", &["title"])).await.unwrap();
        db.create_index("books", unique("by_isbn", &["isbn"])).await.unwrap();
        assert!(db.rename_index("books", "by_title", "by_isbn").await.unwrap_err().is_a(Kind::Duplicate));
        db.rename_index("books", "by_title", "title_lookup").await.unwrap();
        assert_eq!(index_keys(&db, "books").await, ["title_lookup", "by_isbn"]);
        let stored = db.get_collection("books").await.unwrap().indexes().unwrap()[0].clone();
        assert_eq!(stored.attributes, ["title"]);
        db.delete_index("books", "title_lookup").await.unwrap();
        assert_eq!(index_keys(&db, "books").await, ["by_isbn"]);
        assert!(db.delete_index("books", "missing").await.unwrap_err().is_a(Kind::NotFound));
    });
}

#[test]
fn a_unique_index_over_duplicate_values_is_refused_without_metadata() {
    block_on(async {
        let (_, db) = memory().await;
        let any = Role::any();
        let pets = Collection::create(
            "pets",
            "",
            vec![Attribute::string("name", 64), Attribute::integer("age")],
            Vec::new(),
            Some(vec![Permission::create(&any), Permission::read(&any)]),
            false,
            Array::new(),
        )
        .unwrap();
        db.create_collection(pets).await.unwrap();
        let pet = |id: Option<&str>| {
            let mut d = Document::empty();
            if let Some(id) = id {
                d.set(document::ID, s(id)).unwrap();
            }
            d.set("name", s("chester")).unwrap();
            d.set("age", Value::Int(7)).unwrap();
            d
        };
        for id in ["first", "second"] {
            db.create_document("pets", pet(Some(id))).await.unwrap();
        }
        for attribute in ["name", "age"] {
            let error =
                db.create_index("pets", unique(&format!("unique_{attribute}"), &[attribute])).await.unwrap_err();
            assert!(error.is_a(Kind::Unique), "{attribute}: {error:?}");
            assert!(index_keys(&db, "pets").await.is_empty(), "no metadata is left for {attribute}");
        }
        db.create_document("pets", pet(None)).await.unwrap();
        assert_eq!(db.count("pets", Vec::new(), None).await.unwrap(), 3);
    });
}

async fn catalog() -> (Arc<Intercepted>, Database) {
    let (adapter, db) = memory().await;
    let any = Role::any();
    let catalog = Collection::create(
        "catalog",
        "",
        vec![Attribute::string("name", 32), Attribute::string("sku", 32)],
        vec![key("existing", &["sku"])],
        Some(vec![Permission::create(&any), Permission::read(&any)]),
        true,
        Array::new(),
    )
    .unwrap();
    db.create_collection(catalog).await.unwrap();
    (adapter, db)
}

#[test]
fn an_index_only_in_the_schema_is_adopted() {
    block_on(async {
        let (adapter, db) = catalog().await;
        adapter.on(|call| {
            matches!(call, Call::CreateIndex { index, .. } if index.key == "byName")
                .then(|| Reply::Error(Error::duplicate("Index already exists in the schema")))
        });
        assert_eq!(db.create_index("catalog", key("byName", &["name"])).await.unwrap().key, "byName");
        assert_eq!(index_keys(&db, "catalog").await, ["existing", "byName"]);
    });
}

#[test]
fn renaming_an_index_the_schema_no_longer_has_fails() {
    block_on(async {
        let (adapter, db) = catalog().await;
        adapter.memory().delete_index("catalog", "existing").await.unwrap();
        let error = db.rename_index("catalog", "existing", "renamed").await.unwrap_err();
        assert_eq!((error.kind(), error.message()), (Kind::Refused, "Failed to rename index 'existing' to 'renamed'"));
        assert_eq!(index_keys(&db, "catalog").await, ["existing"]);
        assert!(!adapter.memory().rename_index("catalog", "existing", "renamed").await.unwrap());
    });
}

#[test]
fn renaming_an_index_the_schema_already_renamed_completes() {
    block_on(async {
        let (adapter, db) = catalog().await;
        assert!(adapter.memory().rename_index("catalog", "existing", "renamed").await.unwrap());
        db.rename_index("catalog", "existing", "renamed").await.unwrap();
        assert_eq!(index_keys(&db, "catalog").await, ["renamed"]);
    });
}

#[test]
fn a_rename_the_schema_already_applied_is_completed() {
    block_on(async {
        let (adapter, db) = catalog().await;
        let first = std::sync::atomic::AtomicBool::new(true);
        adapter.on(move |call| {
            (matches!(call, Call::RenameIndex { .. }) && first.swap(false, std::sync::atomic::Ordering::SeqCst))
                .then(|| Reply::Error(Error::not_found("Index not found in the schema")))
        });
        db.rename_index("catalog", "existing", "renamed").await.unwrap();
        let renames: Vec<String> = adapter
            .calls_of("renameIndex")
            .into_iter()
            .map(|c| match c {
                Call::RenameIndex { old, new, .. } => format!("{old}->{new}"),
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(renames, ["existing->renamed", "renamed->existing", "existing->renamed"]);
        assert_eq!(index_keys(&db, "catalog").await, ["renamed"]);
    });
}

#[test]
fn deleting_an_index_the_schema_no_longer_has_succeeds() {
    block_on(async {
        let (adapter, db) = catalog().await;
        adapter.on(|call| {
            matches!(call, Call::DeleteIndex { .. })
                .then(|| Reply::Error(Error::not_found("Index not found in the schema")))
        });
        db.delete_index("catalog", "existing").await.unwrap();
        assert!(index_keys(&db, "catalog").await.is_empty());
    });
}

const ASC: Option<OrderDirection> = Some(OrderDirection::Asc);
const DESC: Option<OrderDirection> = Some(OrderDirection::Desc);

fn ordered(name: &str, attributes: &[&str], lengths: Vec<Option<i64>>, orders: Vec<Option<OrderDirection>>) -> Index {
    Index::key(name, attributes.iter().copied(), lengths, orders).unwrap()
}

/// `people` with string attributes under `keys` and `indexes`, on an
/// intercepted Memory.
async fn shrinking(keys: &[&str], indexes: Vec<Index>) -> (Arc<Intercepted>, Database) {
    let (adapter, db) = memory().await;
    people(&db, strings(keys), indexes).await;
    adapter.clear_calls();
    (adapter, db)
}

/// Whether a metadata write lists the attribute `key`.
fn lists(document: &Document, key: &str) -> bool {
    Collection::from_document(document)
        .ok()
        .and_then(|definition| definition.attributes().ok().map(|attributes| attributes.iter().any(|a| a.key == key)))
        .unwrap_or(false)
}

/// Fails the first call `matches` matches with `failure` (`throwOnce()`).
fn once(
    failure: Error,
    matches: impl Fn(&Call) -> bool + Send + Sync + 'static,
) -> impl Fn(&Call) -> Option<Reply> + Send + Sync + 'static {
    let armed = AtomicBool::new(true);
    move |call| (matches(call) && armed.swap(false, Ordering::SeqCst)).then(|| Reply::Error(failure.clone()))
}

fn runtime(message: &str) -> Error {
    Error::new(Kind::Runtime, message)
}

#[test]
fn a_shrink_dispatches_no_index_event_on_an_attribute_delete() {
    block_on(async {
        let (_, db) = memory().await;
        heard_people(&db).await;
        let recorder = listen_past_the_indexes(&db, "year").await;

        db.delete_attribute(PEOPLE, "year").await.unwrap();

        assert_no_index_event(&db, &recorder, Event::AttributeDelete).await;
    });
}

#[test]
fn a_shrink_writes_the_definition_only_with_the_attribute_delete() {
    block_on(async {
        let (adapter, db) = memory().await;
        heard_people(&db).await;
        listen_past_the_indexes(&db, "year").await;
        adapter.clear_calls();

        db.delete_attribute(PEOPLE, "year").await.unwrap();

        assert!(shrunk(&db).await.contains(&("shrunk".to_owned(), vec!["title".to_owned()])));
        let writes = adapter
            .calls_of("updateDocument")
            .into_iter()
            .filter(|call| matches!(call, Call::UpdateDocument { collection, .. } if collection.id() == METADATA))
            .count();
        assert_eq!(writes, 1, "the shrunk index list goes into the definition the delete writes");
    });
}

#[test]
fn a_shrink_dispatches_no_index_event_on_a_relationship_delete() {
    block_on(async {
        let (_, db) = memory().await;
        heard_people(&db).await;
        relate_people(&db).await;
        let recorder = listen_past_the_indexes(&db, "author").await;

        db.delete_relationship(PEOPLE, "author").await.unwrap();

        assert_no_index_event(&db, &recorder, Event::AttributeDelete).await;
    });
}

#[test]
fn a_shrink_dispatches_no_index_event_on_a_collection_delete() {
    block_on(async {
        let (_, db) = memory().await;
        heard_people(&db).await;
        relate_people(&db).await;
        let recorder = listen_past_the_indexes(&db, "author").await;

        db.delete_collection("authors").await.unwrap();

        assert_no_index_event(&db, &recorder, Event::CollectionDelete).await;
    });
}

/// `testAShrinkWritesEachDefinitionOnlyWithTheOperation()` of a delete of
/// `author` through `operation`, which writes `expected` definitions.
async fn a_shrink_writes_each_definition_only_with_the(
    operation: impl AsyncFnOnce(&Database) -> crate::error::Result<()>,
    expected: usize,
) {
    let (adapter, db) = memory().await;
    heard_people(&db).await;
    relate_people(&db).await;
    listen_past_the_indexes(&db, "author").await;
    adapter.clear_calls();

    operation(&db).await.unwrap();

    assert!(shrunk(&db).await.contains(&("shrunk".to_owned(), vec!["title".to_owned()])));
    let writes = adapter
        .calls_of("updateDocument")
        .into_iter()
        .filter(|call| matches!(call, Call::UpdateDocument { collection, .. } if collection.id() == METADATA))
        .count();
    assert_eq!(writes, expected, "the shrunk index lists go into the definitions the operation writes");
}

#[test]
fn a_shrink_writes_each_definition_only_with_the_relationship_delete() {
    block_on(a_shrink_writes_each_definition_only_with_the(
        async |db: &Database| db.delete_relationship(PEOPLE, "author").await,
        2,
    ));
}

#[test]
fn a_shrink_writes_each_definition_only_with_the_collection_delete() {
    block_on(a_shrink_writes_each_definition_only_with_the(
        async |db: &Database| db.delete_collection("authors").await,
        2,
    ));
}

/// `testOnlyAOneWayFlipLeavesTheIndexAnotherTenantListsInTheSharedTable()`
/// of a delete of `author` through `operation`: it drops the column for
/// every tenant, so the index tenant 2 lists goes from the shared table as
/// on `deleteIndex()`, while only tenant 1's definition shrinks.
async fn a_column_drop_removes_the_index_another_tenant_lists_in_the_shared_table(
    operation: impl AsyncFnOnce(&Database) -> crate::error::Result<()>,
) {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let adapter = Intercepted::new();
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let db = Database::new(adapter.clone(), cache);
    db.authorization().add_role("any");
    db.set_database("shrink").set_namespace(&format!("shared_changes_{}", NEXT.fetch_add(1, Ordering::SeqCst)));
    db.set_shared_tables(true).set_tenant(Value::Int(1));
    db.create(None).await.unwrap();
    let attributes = vec![Attribute::string("title", 64), Attribute::string("name", 64), Attribute::integer("year")];
    people(&db, attributes.clone(), Vec::new()).await;
    for tenant in [2, 1] {
        db.set_tenant(Value::Int(tenant));
        if tenant == 2 {
            db.create_collection(people_definition(attributes.clone(), Vec::new())).await.unwrap();
        }
        let authors = Collection::create("authors", "", strings(&["name"]), Vec::new(), None, true, Array::new());
        db.create_collection(authors.unwrap()).await.unwrap();
        relate_people(&db).await;
        let listed = Index::unique("listed", ["author", "name"], vec![None, Some(32)], Vec::new()).unwrap();
        db.create_index(PEOPLE, listed).await.unwrap();
        if tenant == 1 {
            let own = Index::key("own", ["title", "author"], vec![Some(32), None], Vec::new()).unwrap();
            db.create_index(PEOPLE, own).await.unwrap();
        }
    }
    adapter.clear_calls();

    operation(&db).await.unwrap();

    assert_eq!(shrunk(&db).await, [("own".to_owned(), vec!["title".to_owned()])]);
    let changes: Vec<String> = adapter
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::CreateIndex { collection, index } => Some(("create", collection, index.key)),
            Call::DeleteIndex { collection, key } => Some(("delete", collection, key)),
            _ => None,
        })
        .filter(|(_, collection, key)| collection == PEOPLE && !key.starts_with('_'))
        .map(|(change, collection, key)| format!("{change} {collection}.{key}"))
        .collect();
    assert_eq!(changes, ["delete people.listed", "delete people.own", "create people.own"]);
    db.set_tenant(Value::Int(2));
    let listed =
        db.get_collection(PEOPLE).await.unwrap().indexes().unwrap().iter().find(|i| i.key == "listed").cloned();
    assert_eq!(listed.map(|index| index.attributes), Some(vec!["author".to_owned(), "name".to_owned()]));
}

#[test]
fn a_relationship_delete_removes_the_index_another_tenant_lists_in_the_shared_table() {
    block_on(a_column_drop_removes_the_index_another_tenant_lists_in_the_shared_table(async |db: &Database| {
        db.delete_relationship(PEOPLE, "author").await
    }));
}

#[test]
fn a_collection_delete_removes_the_index_another_tenant_lists_in_the_shared_table() {
    block_on(a_column_drop_removes_the_index_another_tenant_lists_in_the_shared_table(async |db: &Database| {
        db.delete_collection("authors").await
    }));
}

/// `testAFailedDeleteRestoresEveryIndexInOrderAndKeepsTheAttribute()`:
/// `failing` fails while `a` is deleted, and the value `a` keeps.
async fn a_failed_delete_restores_every_index_in_order(failing: &'static str, value: Option<&str>) {
    let failure = runtime(&format!("{failing} failed"));
    let (adapter, db) = shrinking(
        &["a", "b", "c"],
        vec![
            key("first", &["c"]),
            Index::unique("pair", ["a", "b"], vec![Some(16), Some(32)], vec![DESC, ASC]).unwrap(),
            ordered("solo", &["a"], Vec::new(), vec![DESC]),
            key("refused", &["a", "b"]),
            ordered("last", &["b"], Vec::new(), vec![DESC]),
        ],
    )
    .await;
    let mut ada = Document::empty();
    ada.set(document::ID, s("ada")).unwrap();
    for (attribute, text) in [("a", "one"), ("b", "same"), ("c", "kept")] {
        ada.set(attribute, s(text)).unwrap();
    }
    db.create_document(PEOPLE, ada).await.unwrap();
    let definitions = db.get_collection(PEOPLE).await.unwrap().indexes().unwrap().to_vec();
    let thrown = failure.clone();
    match failing {
        "updateDocument" => {
            adapter.on(move |call| match call {
                Call::UpdateDocument { collection, document, .. }
                    if collection.id() == METADATA && !lists(document, "a") =>
                {
                    Some(Reply::Error(thrown.clone()))
                }
                _ => None,
            });
        }
        method => {
            adapter.on(once(thrown, move |call| call.method() == method));
        }
    }

    let error = db.delete_attribute(PEOPLE, "a").await.unwrap_err();

    let reached = if error.kind() == Kind::Database { error.previous().cloned() } else { Some(error.clone()) };
    assert_eq!(
        reached.map(|e| (e.kind(), e.message().to_owned())),
        Some((failure.kind(), failure.message().to_owned())),
        "the failure reaches the caller: {}",
        error.message()
    );
    adapter.off();
    assert_eq!(attribute_keys(&db, PEOPLE).await, ["a", "b", "c"]);
    assert_eq!(
        db.get_collection(PEOPLE).await.unwrap().indexes().unwrap(),
        definitions.as_slice(),
        "every index is restored in its place"
    );
    let stored = db.get_document(PEOPLE, "ada", Vec::new(), false).await.unwrap();
    assert_eq!(
        stored.get("a").filter(|a| !matches!(a, Value::Null)),
        value.map(s).as_ref(),
        "a column dropped before the failure is recreated empty"
    );
}

#[test]
fn a_failed_rebuild_restores_every_index_in_order_and_keeps_the_attribute() {
    block_on(a_failed_delete_restores_every_index_in_order("createIndex", Some("one")));
}

#[test]
fn a_failed_column_drop_restores_every_index_in_order_and_keeps_the_attribute() {
    block_on(a_failed_delete_restores_every_index_in_order("deleteAttribute", Some("one")));
}

#[test]
fn a_failed_metadata_write_restores_every_index_in_order_and_keeps_the_attribute() {
    block_on(a_failed_delete_restores_every_index_in_order("updateDocument", None));
}

#[test]
fn a_failed_restore_is_reported_as_an_incomplete_rollback() {
    block_on(async {
        let (adapter, db) = shrinking(&["a", "x"], vec![key("pair", &["a", "x"])]).await;
        adapter.on(|call| {
            matches!(call, Call::CreateIndex { .. }).then(|| Reply::Error(runtime("the engine refused the index")))
        });

        let error = db.delete_attribute(PEOPLE, "x").await.unwrap_err();

        assert_eq!(error.kind(), Kind::Database);
        assert_eq!(
            error.message(),
            "Failed to restore the indexes of 'people' (rollback incomplete): the engine refused the index | Cause: the engine refused the index"
        );
        assert_eq!(error.previous().map(Error::message), Some("the engine refused the index"));
    });
}

#[test]
fn a_failed_restore_after_a_failed_column_recreate_reports_both() {
    block_on(async {
        let (adapter, db) = shrinking(&["a", "x"], vec![key("pair", &["a", "x"])]).await;
        let created = AtomicUsize::new(0);
        adapter.on(move |call| match call {
            Call::UpdateDocument { collection, document, .. }
                if collection.id() == METADATA && !lists(document, "x") =>
            {
                Some(Reply::Error(runtime("the definition could not be written")))
            }
            Call::CreateIndex { .. } if created.fetch_add(1, Ordering::SeqCst) > 0 => {
                Some(Reply::Error(runtime("the index could not be restored")))
            }
            Call::CreateAttribute { .. } => Some(Reply::Error(runtime("the column could not be recreated"))),
            _ => None,
        });

        let error = db.delete_attribute(PEOPLE, "x").await.unwrap_err();

        assert_eq!(error.kind(), Kind::Database);
        assert!(error.message().contains("the index could not be restored"), "{}", error.message());
        assert!(error.message().contains("the column could not be recreated"), "{}", error.message());
    });
}

#[test]
fn an_index_the_engine_no_longer_holds_is_shrunk() {
    block_on(async {
        let (adapter, db) = shrinking(&["a", "b"], vec![key("gone", &["a", "b"])]).await;
        adapter.on(once(Error::not_found("Index not found"), |call| matches!(call, Call::DeleteIndex { .. })));

        db.delete_attribute(PEOPLE, "b").await.unwrap();

        assert_eq!(shrunk(&db).await, [("gone".to_owned(), vec!["a".to_owned()])]);
    });
}

#[test]
fn an_attribute_delete_drops_the_emptied_index_and_rebuilds_the_shrunk_one_in_the_engine_before_the_column() {
    block_on(async {
        let (adapter, db) = shrinking(&["a", "b"], vec![key("only_a", &["a"]), key("pair", &["a", "b"])]).await;

        db.delete_attribute(PEOPLE, "a").await.unwrap();

        let changes: Vec<String> = adapter
            .calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::DeleteIndex { collection, key } => Some((collection, format!("delete index {key}"), key)),
                Call::CreateIndex { collection, index } => {
                    let change = format!("create index {}({})", index.key, index.attributes.join(", "));
                    Some((collection, change, index.key))
                }
                Call::DeleteAttribute { collection, key } => Some((collection, format!("delete attribute {key}"), key)),
                _ => None,
            })
            .filter(|(collection, _, key)| collection == PEOPLE && !key.starts_with('_'))
            .map(|(_, change, _)| change)
            .collect();
        assert_eq!(
            changes,
            ["delete index only_a", "delete index pair", "create index pair(b)", "delete attribute a"],
            "the engine drops every changed index in order, rebuilds the shrunk ones, then drops the column"
        );
    });
}

#[test]
fn memory_lists_the_indexes_other_tenants_define_in_a_shared_table() {
    block_on(async {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
        let db = Database::new(Arc::new(Memory::new()), cache);
        db.authorization().add_role("any");
        db.set_database("shared").set_namespace(&format!("shared_{}", NEXT.fetch_add(1, Ordering::SeqCst)));
        db.set_shared_tables(true).set_tenant(Value::Int(1));
        db.create(None).await.unwrap();
        people(&db, strings(&["title", "name"]), vec![key("own", &["title"])]).await;
        db.set_tenant(Value::Int(2));
        let listed =
            people_definition(strings(&["title", "name"]), vec![key("Listed", &["name"]), key("titled", &["title"])]);
        db.create_collection(listed).await.unwrap();
        let adapter = db.adapter();

        assert_eq!(adapter.shared_indexes(PEOPLE, &Value::Int(1)).await.unwrap(), ["listed", "titled"]);
        assert_eq!(adapter.shared_indexes("PEOPLE", &Value::Int(2)).await.unwrap(), ["own"]);
        assert!(adapter.shared_indexes("authors", &Value::Int(1)).await.unwrap().is_empty());
    });
}

#[test]
fn memory_lists_no_shared_index_without_shared_tables() {
    block_on(async {
        let (adapter, db) = memory().await;
        people(&db, strings(&["title"]), vec![key("own", &["title"])]).await;

        assert!(adapter.memory().shared_indexes(PEOPLE, &Value::Int(1)).await.unwrap().is_empty());
        assert!(adapter.memory().shared_indexes(PEOPLE, &Value::Null).await.unwrap().is_empty());
    });
}

/// What takes a column out of `people` in `ShrinkTest::sharedOperations()`:
/// the attribute it removes, its setup and the operation itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operation {
    AttributeDelete,
    RelationshipDelete,
    CollectionDelete,
    OneWayFlip,
}

impl Operation {
    const ALL: [Operation; 4] =
        [Operation::AttributeDelete, Operation::RelationshipDelete, Operation::CollectionDelete, Operation::OneWayFlip];

    fn removed(self) -> &'static str {
        match self {
            Operation::AttributeDelete => "year",
            _ => "author",
        }
    }

    async fn setup(self, db: &Database) {
        let relationship = match self {
            Operation::AttributeDelete => return,
            Operation::RelationshipDelete | Operation::CollectionDelete => {
                (PEOPLE, Relationship::many_to_one("authors").two_way(true).key("author").two_way_key("people"))
            }
            Operation::OneWayFlip => {
                ("authors", Relationship::one_to_one(PEOPLE).two_way(true).key("person").two_way_key("author"))
            }
        };
        db.create_relationship(relationship.0, relationship.1).await.unwrap();
    }

    async fn run(self, db: &Database) {
        match self {
            Operation::AttributeDelete => db.delete_attribute(PEOPLE, "year").await.unwrap(),
            Operation::RelationshipDelete => db.delete_relationship(PEOPLE, "author").await.unwrap(),
            Operation::CollectionDelete => db.delete_collection("authors").await.unwrap(),
            Operation::OneWayFlip => {
                let flip = relationship::Update { two_way: Some(false), ..relationship::Update::default() };
                db.update_relationship("authors", "person", flip).await.unwrap();
            }
        }
    }
}

/// `authors` with a name.
fn authors() -> Collection {
    Collection::create("authors", "", vec![Attribute::string("name", 64)], Vec::new(), None, true, Array::new())
        .unwrap()
}

/// A database on `memory` under shared tables and `tenant`.
async fn shared(memory: Arc<Memory>, tenant: Value) -> Database {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let db = Database::new(memory, cache);
    db.authorization().add_role("any");
    db.set_database("shrink").set_namespace(&format!("shrink_shared_{}", NEXT.fetch_add(1, Ordering::SeqCst)));
    db.set_shared_tables(true).set_tenant(tenant);
    db.create(None).await.unwrap();
    db
}

/// The user indexes (keys not starting with `_`) Memory holds for `people`.
fn held(memory: &Memory) -> Vec<(String, Vec<String>)> {
    engine_indexes(memory, PEOPLE).into_iter().filter(|(key, _)| !key.starts_with('_')).collect()
}

fn pair(key: &str, attributes: &[&str]) -> (String, Vec<String>) {
    (key.to_owned(), attributes.iter().map(|attribute| (*attribute).to_owned()).collect())
}

#[test]
fn a_shrink_dispatches_no_index_event_on_a_one_way_flip() {
    block_on(async {
        let (_, db) = memory().await;
        heard_people(&db).await;
        Operation::OneWayFlip.setup(&db).await;
        let recorder = listen_past_the_indexes(&db, Operation::OneWayFlip.removed()).await;

        Operation::OneWayFlip.run(&db).await;

        assert_no_index_event(&db, &recorder, Event::AttributeUpdate).await;
    });
}

#[test]
fn only_a_one_way_flip_leaves_the_index_another_tenant_lists_in_the_shared_table() {
    block_on(async {
        for operation in Operation::ALL {
            let memory = Arc::new(Memory::new());
            let db = shared(memory.clone(), Value::Int(1)).await;
            let attributes =
                vec![Attribute::string("title", 64), Attribute::string("name", 64), Attribute::integer("year")];
            people(&db, attributes.clone(), Vec::new()).await;
            let removed = operation.removed();
            for tenant in [2, 1] {
                db.set_tenant(Value::Int(tenant));
                if tenant == 2 {
                    db.create_collection(people_definition(attributes.clone(), Vec::new())).await.unwrap();
                }
                db.create_collection(authors()).await.unwrap();
                operation.setup(&db).await;
                let listed = Index::unique("listed", [removed, "name"], vec![None, Some(32)], Vec::new()).unwrap();
                db.create_index(PEOPLE, listed).await.unwrap();
                if tenant == 1 {
                    let own = Index::key("own", ["title", removed], vec![Some(32), None], Vec::new()).unwrap();
                    db.create_index(PEOPLE, own).await.unwrap();
                }
            }

            operation.run(&db).await;

            assert_eq!(
                shrunk(&db).await,
                [pair("own", &["title"])],
                "{operation:?}: the definition of the tenant shrinks as it does without shared tables"
            );
            let expected = if operation == Operation::OneWayFlip {
                vec![pair("listed", &[removed, "name"]), pair("own", &["title"])]
            } else {
                vec![pair("own", &["title"])]
            };
            assert_eq!(
                held(&memory),
                expected,
                "{operation:?}: a flip keeps the column, so the index tenant 2 lists stays in the engine; a column \
                 drop removes the column for every tenant, so its indexes go as on a delete"
            );
            db.set_tenant(Value::Int(2));
            let definition = db.get_collection(PEOPLE).await.unwrap();
            let listed = definition.indexes().unwrap().iter().find(|index| index.key == "listed").cloned();
            assert_eq!(listed.map(|index| index.attributes), Some(vec![removed.to_owned(), "name".to_owned()]));
        }
    });
}

#[test]
fn a_one_way_flip_on_a_definition_without_a_tenant_drops_the_engine_index() {
    block_on(async {
        let memory = Arc::new(Memory::new());
        let db = shared(memory.clone(), Value::Null).await;
        people(&db, strings(&["name"]), Vec::new()).await;
        db.create_collection(authors()).await.unwrap();
        Operation::OneWayFlip.setup(&db).await;
        let listed = Index::unique("listed", ["author", "name"], vec![None, Some(32)], Vec::new()).unwrap();
        db.create_index(PEOPLE, listed).await.unwrap();
        db.set_tenant(Value::Int(1));

        Operation::OneWayFlip.run(&db).await;

        assert!(shrunk(&db).await.is_empty());
        assert!(held(&memory).is_empty(), "the definition read under tenant 1 is its own, not another tenant's");
    });
}
