//! PHP: the data cases of `tests/unit/Indexes/ShrinkTest.php`, on Memory,
//! SQLite and SQLite under shared tables: a column leaving a collection
//! shrinks the indexes over it or drops them, in the definitions and in the
//! engine.

#![cfg(all(feature = "memory", feature = "sqlite"))]

mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;
use utopia_database::adapter::memory::Memory;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::attribute::{Attribute, Update};
use utopia_database::database::{Hook, METADATA};
use utopia_database::hook::relationships::Relationships;
use utopia_database::{Adapter, Array, Authorization, Capability, Collection, Database, Index, Permission, Role};
use utopia_database::{Value, collection, storage};
use utopia_query::OrderDirection;

use support::doc;

const COLLECTION: &str = "people";

/// Index keys with their attributes, in order.
type Shape = Vec<(String, Vec<String>)>;

/// The adapters every case runs on, by name, and whether the database uses
/// shared tables (`adapters()`).
async fn adapters() -> Vec<(&'static str, Arc<dyn Adapter>, bool)> {
    let sqlite =
        || async { Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap()) as Arc<dyn Adapter> };
    vec![
        ("memory", Arc::new(Memory::new()) as Arc<dyn Adapter>, false),
        ("sqlite", sqlite().await, false),
        ("sqlite shared tables", sqlite().await, true),
    ]
}

/// A database over `adapter` holding `people` with `attributes` (strings of
/// size 64) and `indexes`, open to anyone (`database()`).
async fn database(
    adapter: Arc<dyn Adapter>,
    shared: bool,
    attributes: Vec<Attribute>,
    indexes: Vec<Index>,
) -> Database {
    static NAMESPACES: AtomicUsize = AtomicUsize::new(0);
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let database = Database::new(adapter, cache);
    let authorization = Authorization::new(true);
    authorization.add_role(&Role::any().to_string());
    database.set_authorization(Arc::new(authorization));
    database.set_database("shrink").set_namespace(&format!("shrink_{}", NAMESPACES.fetch_add(1, Ordering::SeqCst)));
    if shared {
        database.set_shared_tables(true).set_tenant(Value::Int(1));
    }
    database.create(None).await.unwrap();
    database.add_hook(Hook::Relationships(Arc::new(Relationships::default()))).unwrap();

    let any = Role::any();
    let permissions =
        vec![Permission::create(&any), Permission::read(&any), Permission::update(&any), Permission::delete(&any)];
    let people =
        Collection::create(COLLECTION, "", attributes, indexes, Some(permissions), false, Array::new()).unwrap();
    database.create_collection(people).await.unwrap();
    database
}

/// String attributes of size 64.
fn strings(keys: &[&str]) -> Vec<Attribute> {
    keys.iter().map(|key| Attribute::string(*key, 64)).collect()
}

fn key(name: &str, attributes: &[&str], lengths: Vec<Option<i64>>, orders: Vec<Option<OrderDirection>>) -> Index {
    Index::key(name, attributes.iter().copied(), lengths, orders).unwrap()
}

fn unique(name: &str, attributes: &[&str]) -> Index {
    Index::unique(name, attributes.iter().copied(), Vec::new(), Vec::new()).unwrap()
}

const ASC: Option<OrderDirection> = Some(OrderDirection::Asc);
const DESC: Option<OrderDirection> = Some(OrderDirection::Desc);

/// The user indexes of `people` (keys not starting with `_`), with their
/// attributes (`indexes()`).
async fn indexes(database: &Database) -> Shape {
    let definition = database.get_collection(COLLECTION).await.unwrap();
    definition
        .indexes()
        .unwrap()
        .iter()
        .filter(|index| !index.key.starts_with('_'))
        .map(|index| (index.key.clone(), index.attributes.clone()))
        .collect()
}

/// The index of `people` under `key` (`index()`).
async fn index(database: &Database, key: &str) -> Index {
    let definition = database.get_collection(COLLECTION).await.unwrap();
    let found = definition.indexes().unwrap().iter().find(|index| index.key == key).cloned();
    found.unwrap_or_else(|| panic!("the collection has no index {key}"))
}

fn expected(pairs: &[(&str, &[&str])]) -> Shape {
    pairs
        .iter()
        .map(|(key, attributes)| ((*key).to_owned(), attributes.iter().map(|a| (*a).to_owned()).collect()))
        .collect()
}

/// The engine holds the indexes the definitions name, where it lists them
/// (`assertSchema()`).
async fn assert_schema(name: &str, database: &Database, expected: &[(String, Vec<String>)]) {
    if !database.adapter().supports(Capability::SchemaIntrospection) {
        return;
    }
    let mut held: Shape = database
        .schema_indexes(COLLECTION)
        .await
        .unwrap()
        .into_iter()
        .filter(|index| !index.name.starts_with('_'))
        .map(|index| (index.name, index.columns.into_iter().filter(|column| column != storage::TENANT).collect()))
        .collect();
    held.sort();
    let mut expected = expected.to_vec();
    expected.sort();
    assert_eq!(held, expected, "{name}: the engine holds the indexes the definitions name");
}

/// Drops an attribute from the engine and the definition, leaving the
/// indexes over it (`forget()`).
async fn forget(database: &Database, key: &str) {
    database.adapter().delete_attribute(COLLECTION, key).await.unwrap();
    let mut definition = database.silent(database.get_collection(COLLECTION)).await.unwrap();
    let attributes = definition
        .attributes()
        .unwrap()
        .iter()
        .filter(|attribute| attribute.key != key)
        .map(|attribute| attribute.to_document().map(Value::from))
        .collect::<utopia_database::Result<Vec<_>>>()
        .unwrap();
    definition.set(collection::ATTRIBUTES, Value::Array(Array::from_list(attributes))).unwrap();
    database.silent(database.update_document(METADATA, COLLECTION, definition.document().clone())).await.unwrap();
}

#[utopia_async::test]
async fn test_an_index_is_shrunk_in_place_keeping_the_lengths_and_orders_of_the_rest_or_dropped_when_emptied() {
    for (name, adapter, shared) in adapters().await {
        let database = database(
            adapter,
            shared,
            strings(&["a", "b", "c"]),
            vec![
                key("first", &["c"], Vec::new(), vec![DESC]),
                key("triple", &["a", "b", "c"], vec![Some(16), Some(32), Some(8)], vec![ASC, DESC, ASC]),
                key("solo", &["b"], Vec::new(), Vec::new()),
                key("mixed", &["B", "c"], vec![Some(16), Some(32)], vec![DESC, ASC]),
                key("last", &["a"], Vec::new(), vec![DESC]),
            ],
        )
        .await;

        database.delete_attribute(COLLECTION, "b").await.unwrap();

        let shrunk = expected(&[("first", &["c"]), ("triple", &["a", "c"]), ("mixed", &["c"]), ("last", &["a"])]);
        assert_eq!(
            indexes(&database).await,
            shrunk,
            "{name}: the shrunk index keeps its position, the emptied one is dropped, the case is ignored"
        );
        let triple = index(&database, "triple").await;
        assert_eq!((triple.lengths, triple.orders), (vec![Some(16), Some(8)], vec![ASC, ASC]), "{name}");
        let mixed = index(&database, "mixed").await;
        assert_eq!((mixed.lengths, mixed.orders), (vec![Some(32)], vec![ASC]), "{name}");
        assert_schema(name, &database, &shrunk).await;
        let updated =
            database.update_attribute(COLLECTION, "c", Update { size: Some(128), ..Update::default() }).await.unwrap();
        assert_eq!(updated.size, Some(128), "{name}: no index left behind blocks an update");

        database.create_index(COLLECTION, key("solo", &["c", "a"], Vec::new(), Vec::new())).await.unwrap();

        let mut reused = shrunk;
        reused.extend(expected(&[("solo", &["c", "a"])]));
        assert_eq!(indexes(&database).await, reused, "{name}: the key of the emptied index can be reused");
        assert_schema(name, &database, &reused).await;
    }
}

#[utopia_async::test]
async fn test_a_shrunk_index_identical_to_another_of_its_type_is_dropped() {
    let rows: Vec<(&str, Vec<Index>, Shape)> = vec![
        (
            "shrunk onto another",
            vec![key("pair", &["a", "b"], Vec::new(), vec![ASC, DESC]), key("single", &["b"], Vec::new(), vec![DESC])],
            expected(&[("single", &["b"])]),
        ),
        (
            "missing orders against ascending",
            vec![key("pair", &["a", "b"], Vec::new(), Vec::new()), key("single", &["b"], Vec::new(), vec![ASC])],
            expected(&[("single", &["b"])]),
        ),
        (
            "null orders against ascending",
            vec![key("pair", &["a", "b"], Vec::new(), vec![None, None]), key("single", &["b"], Vec::new(), vec![ASC])],
            expected(&[("single", &["b"])]),
        ),
        (
            "ascending against missing orders",
            vec![key("pair", &["a", "b"], Vec::new(), vec![ASC, ASC]), key("single", &["b"], Vec::new(), Vec::new())],
            expected(&[("single", &["b"])]),
        ),
        (
            "two shrunk onto each other",
            vec![
                key("first", &["a", "b"], Vec::new(), vec![DESC, ASC]),
                key("second", &["a", "b"], Vec::new(), Vec::new()),
            ],
            expected(&[("first", &["b"])]),
        ),
        (
            "another type is kept",
            vec![key("pair", &["a", "b"], Vec::new(), Vec::new()), unique("single", &["b"])],
            expected(&[("pair", &["b"]), ("single", &["b"])]),
        ),
    ];

    for (row, declared, shrunk) in rows {
        for (name, adapter, shared) in adapters().await {
            let database = database(adapter, shared, strings(&["a", "b"]), declared.clone()).await;

            database.delete_attribute(COLLECTION, "a").await.unwrap();

            assert_eq!(
                indexes(&database).await,
                shrunk,
                "{name}, {row}: a missing order is the same as ascending, another type is no duplicate"
            );
            assert_schema(&format!("{name}, {row}"), &database, &shrunk).await;
        }
    }
}

#[utopia_async::test]
async fn test_a_shrunk_full_column_index_is_kept_beside_a_prefix_index_where_identical_indexes_are_allowed() {
    for (name, adapter, shared) in adapters().await {
        let database = database(
            adapter,
            shared,
            strings(&["a", "b"]),
            vec![key("pair", &["a", "b"], Vec::new(), Vec::new()), key("prefix", &["b"], vec![Some(8)], Vec::new())],
        )
        .await;

        database.delete_attribute(COLLECTION, "a").await.unwrap();

        let shrunk = if database.adapter().supports(Capability::IndexIdentical) {
            expected(&[("pair", &["b"]), ("prefix", &["b"])])
        } else {
            expected(&[("prefix", &["b"])])
        };
        assert_eq!(
            indexes(&database).await,
            shrunk,
            "{name}: a full column index differs from a prefix index only where the engine tells them apart"
        );
        assert_eq!(index(&database, "prefix").await.lengths, [Some(8)], "{name}");
        assert_schema(name, &database, &shrunk).await;
    }
}

#[utopia_async::test]
async fn test_a_unique_index_losing_an_attribute_is_dropped_over_duplicate_data_while_a_key_index_shrinks() {
    for (name, adapter, shared) in adapters().await {
        let database = database(
            adapter,
            shared,
            strings(&["a", "b"]),
            vec![
                key("first", &["b"], Vec::new(), vec![DESC]),
                unique("pair", &["a", "b"]),
                key("last", &["a", "b"], Vec::new(), Vec::new()),
            ],
        )
        .await;
        database.create_document(COLLECTION, doc(json!({"$id": "ada", "a": "one", "b": "same"}))).await.unwrap();
        database.create_document(COLLECTION, doc(json!({"$id": "grace", "a": "two", "b": "same"}))).await.unwrap();

        database.delete_attribute(COLLECTION, "a").await.unwrap();

        let definition = database.get_collection(COLLECTION).await.unwrap();
        let attributes: Vec<&str> = definition.attributes().unwrap().iter().map(|a| a.key.as_str()).collect();
        assert_eq!(attributes, ["b"], "{name}");
        let shrunk = expected(&[("first", &["b"]), ("last", &["b"])]);
        assert_eq!(indexes(&database).await, shrunk, "{name}: a unique index is dropped, never shrunk");
        assert_schema(name, &database, &shrunk).await;
        database.create_document(COLLECTION, doc(json!({"$id": "linus", "b": "same"}))).await.unwrap();
        assert_eq!(
            database.count(COLLECTION, Vec::new(), None).await.unwrap(),
            3,
            "{name}: no unique index is left on the rest"
        );
    }
}

#[utopia_async::test]
async fn test_deleting_an_object_attribute_removes_the_paths_under_it_whatever_their_case() {
    let mut attributes = vec![Attribute::object("profile")];
    attributes.extend(strings(&["name", "profile.name", "b"]));
    let database = database(
        Arc::new(Memory::new()),
        false,
        attributes,
        vec![
            key("by_city", &["profile.city", "b", "name"], Vec::new(), vec![DESC, None, ASC]),
            key("by_country", &["Profile.country"], Vec::new(), Vec::new()),
            key("by_profile_name", &["profile.name"], Vec::new(), Vec::new()),
        ],
    )
    .await;

    database.delete_attribute(COLLECTION, "b").await.unwrap();

    assert_eq!(
        indexes(&database).await,
        expected(&[
            ("by_city", &["profile.city", "name"]),
            ("by_country", &["Profile.country"]),
            ("by_profile_name", &["profile.name"]),
        ]),
        "a path into a declared object stays"
    );

    database.delete_attribute(COLLECTION, "profile").await.unwrap();

    assert_eq!(
        indexes(&database).await,
        expected(&[("by_city", &["name"]), ("by_profile_name", &["profile.name"])]),
        "an attribute whose own key has the dotted prefix stays"
    );
    assert_eq!(index(&database, "by_city").await.orders, [ASC]);
}

#[utopia_async::test]
async fn test_an_index_on_an_undeclared_attribute_outlives_the_delete_of_another() {
    for (name, adapter, shared) in adapters().await {
        let database = database(
            adapter,
            shared,
            strings(&["a", "b", "ghost"]),
            vec![unique("pair", &["a", "ghost"]), key("created", &["$createdAt", "b"], Vec::new(), Vec::new())],
        )
        .await;
        forget(&database, "ghost").await;

        database.delete_attribute(COLLECTION, "b").await.unwrap();

        assert_eq!(
            indexes(&database).await,
            expected(&[("pair", &["a", "ghost"]), ("created", &["$createdAt"])]),
            "{name}: only the deleted attribute leaves an index"
        );
    }
}
