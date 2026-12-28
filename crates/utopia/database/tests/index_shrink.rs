//! PHP: the data cases of `tests/unit/Indexes/ShrinkTest.php`, on Memory,
//! SQLite and SQLite under shared tables, and those of
//! `tests/unit/Relationships/RelationshipSchemaTest.php` that delete a
//! relationship or a collection, flip a one-to-one one way, rename a
//! relationship in the user indexes or index a relationship, on Memory and
//! SQLite: a column leaving a collection shrinks the indexes over it or drops
//! them, and a renamed one is renamed in them, in the definitions and in the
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
use utopia_database::relationship::{self, RelationshipSide, RelationshipType};
use utopia_database::{
    Adapter, Array, Authorization, Capability, Collection, Database, Index, Permission, Relationship, Role,
};
use utopia_database::{Kind, Value, collection, storage};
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
    database_in("shrink", adapter, shared, attributes, indexes).await
}

/// [`database()`] in `schema`, dropped first where a server kept it from
/// an earlier run.
async fn database_in(
    schema: &str,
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
    database.set_database(schema).set_namespace(&format!("shrink_{}", NAMESPACES.fetch_add(1, Ordering::SeqCst)));
    if shared {
        database.set_shared_tables(true).set_tenant(Value::Int(1));
    }
    let _ = database.delete(None).await;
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
        .map(|(key, attributes)| {
            ((*key).to_owned(), attributes.iter().map(|attribute| (*attribute).to_owned()).collect())
        })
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
        let attributes: Vec<&str> =
            definition.attributes().unwrap().iter().map(|attribute| attribute.key.as_str()).collect();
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

/// The adapters `RelationshipSchemaTest` runs on, by name (`adapters()`).
async fn relationship_adapters() -> Vec<(&'static str, Arc<dyn Adapter>)> {
    vec![
        ("memory", Arc::new(Memory::new()) as Arc<dyn Adapter>),
        ("sqlite", Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap()) as Arc<dyn Adapter>),
    ]
}

/// A database over `adapter` holding `books` with a title and `authors`
/// with a name, open to anyone (`RelationshipSchemaTest::database()`).
async fn library(adapter: Arc<dyn Adapter>) -> Database {
    static NAMESPACES: AtomicUsize = AtomicUsize::new(0);
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let database = Database::new(adapter, cache);
    let authorization = Authorization::new(true);
    authorization.add_role(&Role::any().to_string());
    database.set_authorization(Arc::new(authorization));
    database
        .set_database("relationship_schema")
        .set_namespace(&format!("relationship_schema_{}", NAMESPACES.fetch_add(1, Ordering::SeqCst)));
    database.create(None).await.unwrap();
    database.add_hook(Hook::Relationships(Arc::new(Relationships::default()))).unwrap();

    let any = Role::any();
    let permissions =
        vec![Permission::create(&any), Permission::read(&any), Permission::update(&any), Permission::delete(&any)];
    for (id, attribute) in [("books", "title"), ("authors", "name")] {
        let definition = Collection::create(
            id,
            "",
            strings(&[attribute]),
            Vec::new(),
            Some(permissions.clone()),
            true,
            Array::new(),
        )
        .unwrap();
        database.create_collection(definition).await.unwrap();
    }
    database
}

/// The keys of the attributes of `collection` (`attributeKeys()`).
async fn attribute_keys(database: &Database, collection: &str) -> Vec<String> {
    let definition = database.get_collection(collection).await.unwrap();
    definition.attributes().unwrap().iter().map(|attribute| attribute.key.clone()).collect()
}

/// The keys of the indexes of `collection` (`indexKeys()`).
async fn index_keys(database: &Database, collection: &str) -> Vec<String> {
    let definition = database.get_collection(collection).await.unwrap();
    definition.indexes().unwrap().iter().map(|index| index.key.clone()).collect()
}

/// The index of `collection` under `key` (`index()`).
async fn index_of(database: &Database, collection: &str, key: &str) -> Option<Index> {
    let definition = database.get_collection(collection).await.unwrap();
    definition.indexes().unwrap().iter().find(|index| index.key == key).cloned()
}

/// The attributes of the index of `collection` under `key`
/// (`indexAttributes()`).
async fn index_attributes(database: &Database, collection: &str, key: &str) -> Vec<String> {
    index_of(database, collection, key).await.map(|index| index.attributes).unwrap_or_default()
}

/// Whether the engine lists its indexes (`instanceof SQLite`).
fn introspects(database: &Database) -> bool {
    database.adapter().supports(Capability::SchemaIntrospection)
}

/// The columns of the engine's index of `collection` named `key`
/// (`schemaColumns()`).
async fn schema_columns(database: &Database, collection: &str, key: &str) -> Option<Vec<String>> {
    let indexes = database.schema_indexes(collection).await.unwrap();
    indexes.into_iter().find(|index| index.name == key).map(|index| index.columns)
}

/// The names of the engine's indexes of `collection`, sorted
/// (`schemaIndexIds()`).
async fn schema_index_ids(database: &Database, collection: &str) -> Vec<String> {
    let mut ids: Vec<String> =
        database.schema_indexes(collection).await.unwrap().into_iter().map(|index| index.name).collect();
    ids.sort();
    ids
}

fn owned(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[utopia_async::test]
async fn test_deleting_a_relationship_shrinks_the_indexes_of_both_sides_and_drops_the_unique_ones() {
    let rows = [
        ("from the parent", "books", "title", "books", "author"),
        ("from the child", "books", "title", "authors", "book"),
        ("self-referencing", "authors", "name", "authors", "author"),
    ];
    for (row, parent, other, collection, removed) in rows {
        for (name, adapter) in relationship_adapters().await {
            let case = format!("{name}, {row}");
            let database = library(adapter).await;
            let relationship = Relationship::one_to_one("authors").two_way(true).key("author").two_way_key("book");
            database.create_relationship(parent, relationship).await.unwrap();
            for index in [
                key("by_author", &["author"], Vec::new(), vec![DESC]),
                key("other_author", &[other, "author"], vec![Some(32), None], vec![DESC, ASC]),
                unique("author_other", &["author", other]),
            ] {
                database.create_index(parent, index).await.unwrap();
            }
            database
                .create_index("authors", key("name_book", &["name", "book"], Vec::new(), vec![ASC, DESC]))
                .await
                .unwrap();
            database.create_index("authors", unique("book_name", &["book", "name"])).await.unwrap();

            database.delete_relationship(collection, removed).await.unwrap();

            assert!(!attribute_keys(&database, parent).await.contains(&"author".to_owned()), "{case}");
            assert!(!attribute_keys(&database, "authors").await.contains(&"book".to_owned()), "{case}");
            let remaining: Vec<(&str, &[&str])> = if parent == "authors" {
                vec![("authors", &["other_author", "name_book"])]
            } else {
                vec![("books", &["other_author"]), ("authors", &["name_book"])]
            };
            for (target, keys) in remaining {
                assert_eq!(
                    index_keys(&database, target).await,
                    owned(keys),
                    "{case}: the relationship, emptied and unique indexes are dropped and the rest shrunk in place"
                );
            }
            let shrunk = index_of(&database, parent, "other_author").await.unwrap();
            assert_eq!(shrunk.attributes, [other], "{case}");
            assert_eq!(shrunk.lengths, [Some(32)], "{case}");
            assert_eq!(shrunk.orders, [DESC], "{case}");
            assert_eq!(index_attributes(&database, "authors", "name_book").await, ["name"], "{case}");
            if introspects(&database) {
                assert_eq!(schema_columns(&database, parent, "other_author").await, Some(owned(&[other])), "{case}");
                assert_eq!(schema_columns(&database, "authors", "name_book").await, Some(owned(&["name"])), "{case}");
                assert_eq!(schema_columns(&database, parent, "author_other").await, None, "{case}");
                assert_eq!(schema_columns(&database, "authors", "book_name").await, None, "{case}");
            }

            let mut targets = vec![(parent, other)];
            if parent != "authors" {
                targets.push(("authors", "name"));
            }
            for (target, attribute) in targets {
                for id in ["first", "second"] {
                    database.create_document(target, doc(json!({"$id": id, attribute: "Same"}))).await.unwrap();
                }
                assert_eq!(
                    database.count(target, Vec::new(), None).await.unwrap(),
                    2,
                    "{case}: no unique index is left on {target}.{attribute}"
                );
            }
        }
    }
}

#[utopia_async::test]
async fn test_a_pruned_index_identical_to_a_relationship_index_is_deleted() {
    let many_to_one = Relationship::many_to_one("authors").key("author");
    let rows = [
        ("without orders", many_to_one.clone(), Vec::new(), true),
        ("in ascending order", many_to_one.clone(), vec![ASC, ASC], true),
        ("in descending order", many_to_one, vec![DESC, ASC], false),
        ("beside a unique relationship index", Relationship::one_to_one("authors").key("author"), Vec::new(), false),
    ];
    for (row, relationship, orders, identical) in rows {
        for (name, adapter) in relationship_adapters().await {
            let case = format!("{name}, {row}");
            let database = library(adapter).await;
            database.create_relationship("books", relationship.clone()).await.unwrap();
            let editor = Relationship::many_to_one("authors").key("editor").two_way_key("edited");
            database.create_relationship("books", editor).await.unwrap();
            database
                .create_index("books", key("author_editor", &["author", "editor"], Vec::new(), orders.clone()))
                .await
                .unwrap();
            let kept = index_of(&database, "books", "_index_author").await;

            database.delete_relationship("books", "editor").await.unwrap();

            let expected =
                if identical { owned(&["_index_author"]) } else { owned(&["_index_author", "author_editor"]) };
            assert_eq!(index_keys(&database, "books").await, expected, "{case}");
            assert_eq!(
                index_of(&database, "books", "_index_author").await,
                kept,
                "{case}: the relationship index is kept as it was"
            );
            let pruned = index_of(&database, "books", "author_editor").await;
            assert_eq!(
                pruned.as_ref().map(|index| index.attributes.clone()),
                (!identical).then(|| owned(&["author"])),
                "{case}"
            );
            assert_eq!(
                pruned.map(|index| index.orders),
                (!identical).then(|| orders.iter().take(1).copied().collect()),
                "{case}"
            );
            if introspects(&database) {
                assert_eq!(
                    schema_columns(&database, "books", "author_editor").await,
                    (!identical).then(|| owned(&["author"])),
                    "{case}"
                );
                assert_eq!(
                    schema_columns(&database, "books", "_index_author").await,
                    Some(owned(&["author"])),
                    "{case}"
                );
            }
        }
    }
}

#[utopia_async::test]
async fn test_a_self_relationship_is_created_renamed_and_deleted_with_its_indexes() {
    let rows = [
        (
            "one to one",
            Relationship::one_to_one("nodes").two_way(true).key("next").two_way_key("previous"),
            ("successor", "predecessor"),
            vec!["next", "previous"],
        ),
        (
            "one to many",
            Relationship::one_to_many("nodes").two_way(true).key("children").two_way_key("parent"),
            ("offspring", "ancestor"),
            vec!["parent"],
        ),
        (
            "many to one",
            Relationship::many_to_one("nodes").two_way(true).key("parent").two_way_key("children"),
            ("ancestor", "offspring"),
            vec!["parent"],
        ),
    ];
    let others = ["name", "rank"];
    for (row, relationship, (new_key, new_two_way_key), valued) in rows {
        for (name, adapter) in relationship_adapters().await {
            let case = format!("{name}, {row}");
            let database = library(adapter).await;
            let nodes = Collection::create(
                "nodes",
                "",
                vec![Attribute::string("name", 64), Attribute::integer("rank")],
                Vec::new(),
                None,
                true,
                Array::new(),
            )
            .unwrap();
            database.create_collection(nodes).await.unwrap();
            let old = relationship.key.clone().unwrap();
            let renamed = |valued: &str| if valued == old { new_key } else { new_two_way_key };

            database.create_relationship("nodes", relationship.clone()).await.unwrap();
            for (position, valued_key) in valued.iter().enumerate() {
                assert_eq!(
                    index_attributes(&database, "nodes", &format!("_index_{valued_key}")).await,
                    [*valued_key],
                    "{case}"
                );
                let index = key(&format!("by_{valued_key}"), &[valued_key, others[position]], Vec::new(), Vec::new());
                database.create_index("nodes", index).await.unwrap();
            }

            let update = relationship::Update {
                key: Some(new_key.to_owned()),
                two_way_key: Some(new_two_way_key.to_owned()),
                ..relationship::Update::default()
            };
            database.update_relationship("nodes", &old, update).await.unwrap();

            assert_eq!(
                attribute_keys(&database, "nodes").await,
                owned(&["name", "rank", new_key, new_two_way_key]),
                "{case}"
            );
            for (position, valued_key) in valued.iter().enumerate() {
                let renamed = renamed(valued_key);
                let by = format!("by_{valued_key}");
                let relationship_index = format!("_index_{renamed}");
                assert_eq!(index_attributes(&database, "nodes", &by).await, [renamed, others[position]], "{case}");
                assert_eq!(index_attributes(&database, "nodes", &relationship_index).await, [renamed], "{case}");
                if introspects(&database) {
                    assert_eq!(
                        schema_columns(&database, "nodes", &by).await,
                        Some(owned(&[renamed, others[position]])),
                        "{case}"
                    );
                    assert_eq!(
                        schema_columns(&database, "nodes", &relationship_index).await,
                        Some(owned(&[renamed])),
                        "{case}"
                    );
                }
            }

            database.delete_relationship("nodes", new_key).await.unwrap();

            assert_eq!(attribute_keys(&database, "nodes").await, owned(&others), "{case}");
            let by: Vec<String> = valued.iter().map(|valued_key| format!("by_{valued_key}")).collect();
            assert_eq!(index_keys(&database, "nodes").await, by, "{case}");
            for (position, valued_key) in valued.iter().enumerate() {
                let by = format!("by_{valued_key}");
                assert_eq!(index_attributes(&database, "nodes", &by).await, [others[position]], "{case}");
                if introspects(&database) {
                    assert_eq!(
                        schema_columns(&database, "nodes", &by).await,
                        Some(owned(&[others[position]])),
                        "{case}"
                    );
                }
            }

            database.create_relationship("nodes", relationship.clone()).await.unwrap();
            database.delete_collection("nodes").await.unwrap();
            assert!(database.silent(database.find_collection("nodes")).await.unwrap().is_none(), "{case}");
        }
    }
}

/// A relationship from `books` to `authors` of `kind` (`cascading()`).
fn cascading(kind: RelationshipType, two_way: bool, key: &str, two_way_key: &str) -> Relationship {
    let relationship = match kind {
        RelationshipType::OneToOne => Relationship::one_to_one("authors"),
        RelationshipType::OneToMany => Relationship::one_to_many("authors"),
        RelationshipType::ManyToOne => Relationship::many_to_one("authors"),
        RelationshipType::ManyToMany => Relationship::many_to_many("authors"),
    };
    relationship.two_way(two_way).key(key).two_way_key(two_way_key)
}

#[utopia_async::test]
async fn test_deleting_a_collection_removes_its_relationships_and_shrinks_the_related_indexes() {
    let kinds = [
        RelationshipType::OneToOne,
        RelationshipType::OneToMany,
        RelationshipType::ManyToOne,
        RelationshipType::ManyToMany,
    ];
    let mut rows: Vec<(String, Vec<Relationship>)> = Vec::new();
    for kind in kinds {
        for two_way in [true, false] {
            let direction = if two_way { "two way" } else { "one way" };
            rows.push((format!("{} {direction}", kind.as_str()), vec![cascading(kind, two_way, "author", "works")]));
        }
    }
    rows.push((
        "two relationships into one collection".to_owned(),
        vec![
            cascading(RelationshipType::ManyToOne, true, "writer", "written"),
            cascading(RelationshipType::ManyToOne, true, "editor", "edited"),
        ],
    ));

    for deleted in [RelationshipSide::Parent, RelationshipSide::Child] {
        for (row, relationships) in &rows {
            for (name, adapter) in relationship_adapters().await {
                let case = format!("{name} {row} deleting the {deleted:?}");
                let database = library(adapter).await;
                database.create_attribute("books", Attribute::integer("pages")).await.unwrap();
                database.create_attribute("authors", Attribute::integer("born")).await.unwrap();
                for relationship in relationships {
                    database.create_relationship("books", relationship.clone()).await.unwrap();
                }
                let (deleted_collection, survivor, side, first, second) = if deleted == RelationshipSide::Parent {
                    ("books", "authors", RelationshipSide::Child, "name", "born")
                } else {
                    ("authors", "books", RelationshipSide::Parent, "title", "pages")
                };
                let keys: Vec<String> = relationships
                    .iter()
                    .filter(|relationship| relationship.has_column(side))
                    .map(|relationship| {
                        let key = if side == RelationshipSide::Parent {
                            &relationship.key
                        } else {
                            &relationship.two_way_key
                        };
                        key.clone().unwrap_or_default()
                    })
                    .collect();
                if !keys.is_empty() {
                    let mut attributes = keys.clone();
                    attributes.push(second.to_owned());
                    let mut orders = vec![DESC; keys.len()];
                    orders.push(ASC);
                    let index = Index::key("with_relationship", attributes, Vec::new(), orders).unwrap();
                    database.create_index(survivor, index).await.unwrap();
                }
                database.create_index(survivor, key("by_first", &[first], Vec::new(), Vec::new())).await.unwrap();
                if !keys.is_empty() {
                    let mut attributes = vec![first.to_owned()];
                    attributes.extend(keys.iter().cloned());
                    let mut lengths = vec![Some(32)];
                    lengths.resize(keys.len() + 1, None);
                    let index = Index::unique("unique_relationship", attributes, lengths, Vec::new()).unwrap();
                    database.create_index(survivor, index).await.unwrap();
                }

                database.delete_collection(deleted_collection).await.unwrap();

                let collections = database.authorization().skip(database.list_collections(100, 0)).await.unwrap();
                let ids: Vec<String> = collections.iter().map(|collection| collection.id().to_owned()).collect();
                assert_eq!(ids, [survivor], "{case}: the deleted collection and any junction are gone");
                assert_eq!(
                    attribute_keys(&database, survivor).await,
                    [first, second],
                    "{case}: the survivor keeps no relationship attribute"
                );
                let expected =
                    if keys.is_empty() { owned(&["by_first"]) } else { owned(&["with_relationship", "by_first"]) };
                assert_eq!(
                    index_keys(&database, survivor).await,
                    expected,
                    "{case}: relationship and unique indexes over a removed key are deleted"
                );
                assert_eq!(index_attributes(&database, survivor, "by_first").await, [first], "{case}");
                if !keys.is_empty() {
                    let shrunk = index_of(&database, survivor, "with_relationship").await.unwrap();
                    assert_eq!(shrunk.attributes, [second], "{case}");
                    assert_eq!(shrunk.orders, [ASC], "{case}: the order of the remaining attribute is kept");
                }
                if introspects(&database) {
                    let held: Vec<String> = schema_index_ids(&database, survivor)
                        .await
                        .into_iter()
                        .filter(|id| !id.starts_with('_'))
                        .collect();
                    let expected =
                        if keys.is_empty() { owned(&["by_first"]) } else { owned(&["by_first", "with_relationship"]) };
                    assert_eq!(held, expected, "{case}: the engine holds only the kept indexes");
                    assert_eq!(
                        schema_columns(&database, survivor, "with_relationship").await,
                        (!keys.is_empty()).then(|| owned(&[second])),
                        "{case}"
                    );
                }
            }
        }
    }
}

#[utopia_async::test]
async fn test_deleting_a_self_referencing_collection_shrinks_only_the_other_collection() {
    let rows = [
        ("one to one", Relationship::one_to_one("books").two_way(true).key("next").two_way_key("previous"), "next"),
        (
            "one to many",
            Relationship::one_to_many("books").two_way(true).key("children").two_way_key("parent"),
            "parent",
        ),
        (
            "many to one",
            Relationship::many_to_one("books").two_way(true).key("parent").two_way_key("children"),
            "parent",
        ),
    ];
    for (row, relationship, valued) in rows {
        for (name, adapter) in relationship_adapters().await {
            let case = format!("{name} {row}");
            let database = library(adapter).await;
            database.create_relationship("books", relationship.clone()).await.unwrap();
            let authored = Relationship::one_to_many("authors").two_way(true).key("authors").two_way_key("book");
            database.create_relationship("books", authored).await.unwrap();
            database.create_index("books", unique("link_title", &[valued, "title"])).await.unwrap();
            database
                .create_index("authors", key("book_name", &["book", "name"], Vec::new(), Vec::new()))
                .await
                .unwrap();
            database.create_document("books", doc(json!({"$id": "root", "title": "Root"}))).await.unwrap();
            database
                .create_document("books", doc(json!({"$id": "middle", "title": "Same", valued: "root"})))
                .await
                .unwrap();
            database
                .create_document("books", doc(json!({"$id": "leaf", "title": "Same", valued: "middle"})))
                .await
                .unwrap();
            database
                .create_document("authors", doc(json!({"$id": "ada", "name": "Ada", "book": "leaf"})))
                .await
                .unwrap();

            database.delete_collection("books").await.unwrap();

            assert!(
                database.silent(database.find_collection("books")).await.unwrap().is_none(),
                "{case}: the indexes of the deleted collection are never rebuilt into a duplicate"
            );
            assert_eq!(attribute_keys(&database, "authors").await, ["name"], "{case}");
            assert_eq!(index_keys(&database, "authors").await, ["book_name"], "{case}");
            assert_eq!(index_attributes(&database, "authors", "book_name").await, ["name"], "{case}");
            assert_eq!(
                database.count("authors", Vec::new(), None).await.unwrap(),
                1,
                "{case}: the related documents are kept"
            );
            if introspects(&database) {
                assert_eq!(schema_columns(&database, "authors", "book_name").await, Some(owned(&["name"])), "{case}");
                assert_eq!(schema_columns(&database, "authors", "_index_book").await, None, "{case}");
            }
        }
    }
}

/// The relationship stored under `key` on `collection` (`relationship()`).
async fn relationship_of(database: &Database, collection: &str, key: &str) -> Relationship {
    let definition = database.get_collection(collection).await.unwrap();
    let found = definition
        .attributes()
        .unwrap()
        .iter()
        .find(|attribute| attribute.key == key)
        .and_then(|attribute| attribute.relationship.clone());
    found.unwrap_or_else(|| panic!("{collection} has no relationship {key}"))
}

/// The relationship indexes of `collection` with their attributes, by key
/// (`relationshipIndexes()`).
async fn relationship_indexes(database: &Database, collection: &str) -> Shape {
    let definition = database.get_collection(collection).await.unwrap();
    let mut indexes: Shape = definition
        .indexes()
        .unwrap()
        .iter()
        .filter(|index| index.key.starts_with(Index::RELATIONSHIP_PREFIX))
        .map(|index| (index.key.clone(), index.attributes.clone()))
        .collect();
    indexes.sort();
    indexes
}

/// The engine's relationship indexes of `collection` with their columns, by
/// name (`relationshipSchemaIndexes()`).
async fn relationship_schema_indexes(database: &Database, collection: &str) -> Shape {
    let mut indexes: Shape = database
        .schema_indexes(collection)
        .await
        .unwrap()
        .into_iter()
        .filter(|index| index.name.starts_with(Index::RELATIONSHIP_PREFIX))
        .map(|index| (index.name, index.columns))
        .collect();
    indexes.sort();
    indexes
}

fn one_way(key: Option<&str>, two_way_key: Option<&str>) -> relationship::Update {
    relationship::Update {
        key: key.map(str::to_owned),
        two_way_key: two_way_key.map(str::to_owned),
        two_way: Some(false),
        on_delete: None,
    }
}

#[utopia_async::test]
async fn test_a_one_way_flip_of_a_one_to_one_shrinks_or_drops_the_child_user_indexes() {
    let child = expected(&[("_index_book", &["book"])]);
    let self_referencing = expected(&[("_index_author", &["author"]), ("_index_book", &["book"])]);
    let rows: Vec<(&str, &str, &str, &str, relationship::Update, &str, &Shape)> = vec![
        ("from the parent", "books", "books", "author", one_way(None, None), "book", &child),
        ("from the child", "books", "authors", "book", one_way(None, None), "book", &child),
        (
            "from the parent renaming the child key",
            "books",
            "books",
            "author",
            one_way(None, Some("work")),
            "work",
            &child,
        ),
        ("from the child renaming its key", "books", "authors", "book", one_way(Some("work"), None), "work", &child),
        ("of a self-relationship", "authors", "authors", "author", one_way(None, None), "book", &self_referencing),
        (
            "of a self-relationship renaming the child key",
            "authors",
            "authors",
            "author",
            one_way(None, Some("work")),
            "work",
            &self_referencing,
        ),
    ];

    for (row, parent, collection, key, update, child_key, relationship_index_list) in rows {
        for (adapter_name, adapter) in relationship_adapters().await {
            let name = format!("{adapter_name} {row}");
            let database = library(adapter).await;
            let one_to_one = Relationship::one_to_one("authors").two_way(true).key("author").two_way_key("book");
            database.create_relationship(parent, one_to_one).await.unwrap();
            database.create_index("authors", self::key("by_name", &["name"], Vec::new(), vec![DESC])).await.unwrap();
            database
                .create_index(
                    "authors",
                    self::key("book_name", &["book", "name"], vec![None, Some(32)], vec![DESC, ASC]),
                )
                .await
                .unwrap();
            database.create_index("authors", self::key("by_book", &["book"], Vec::new(), vec![DESC])).await.unwrap();
            database.create_index("authors", unique("name_book", &["name", "book"])).await.unwrap();

            database.update_relationship(collection, key, update.clone()).await.unwrap();

            assert!(!relationship_of(&database, parent, "author").await.two_way, "{name}");
            assert!(!relationship_of(&database, "authors", child_key).await.two_way, "{name}");
            let definition = database.get_collection("authors").await.unwrap();
            let user_indexes: Vec<String> = definition
                .indexes()
                .unwrap()
                .iter()
                .filter(|index| !index.key.starts_with(Index::RELATIONSHIP_PREFIX))
                .map(|index| index.key.clone())
                .collect();
            assert_eq!(
                user_indexes,
                ["by_name", "book_name"],
                "{name}: every user index on the child key is shrunk or dropped in its place"
            );
            let shrunk = index_of(&database, "authors", "book_name").await.unwrap();
            assert_eq!(
                (shrunk.attributes, shrunk.lengths, shrunk.orders),
                (vec!["name".to_owned()], vec![Some(32)], vec![ASC]),
                "{name}"
            );
            assert_eq!(
                index_attributes(&database, parent, "_index_author").await,
                ["author"],
                "{name}: the parent keeps its relationship index"
            );
            assert_eq!(
                &relationship_indexes(&database, "authors").await,
                relationship_index_list,
                "{name}: the child keeps its relationship index on the column the flip leaves under its old key"
            );
            if database.adapter().supports(Capability::SchemaIntrospection) {
                assert_eq!(&relationship_schema_indexes(&database, "authors").await, relationship_index_list, "{name}");
                assert_eq!(
                    schema_columns(&database, "authors", "book_name").await,
                    Some(vec!["name".to_owned()]),
                    "{name}"
                );
                assert_eq!(schema_columns(&database, "authors", "by_book").await, None, "{name}");
                assert_eq!(schema_columns(&database, "authors", "name_book").await, None, "{name}");
            }

            let updated = database
                .update_attribute("authors", "name", Update { size: Some(128), ..Update::default() })
                .await
                .unwrap();
            assert_eq!(
                updated.size,
                Some(128),
                "{name}: an attribute that shared an index with the child key can be altered"
            );

            let error = database
                .create_index("authors", self::key("by_child", &[child_key], Vec::new(), Vec::new()))
                .await
                .unwrap_err();
            assert_eq!(
                (error.kind(), error.message().to_owned()),
                (
                    Kind::Index,
                    format!(
                        "Cannot index relationship \"{child_key}\": its value is stored on the related collection."
                    )
                ),
                "{name}: the child key of a one-way relationship cannot be indexed"
            );
        }
    }
}

#[utopia_async::test]
async fn test_flipping_a_self_relationship_one_way_while_renaming_it_rebuilds_its_index_under_the_new_key() {
    for (name, adapter) in relationship_adapters().await {
        let database = library(adapter).await;
        let self_relationship = Relationship::one_to_one("books").key("sequel").two_way(true).two_way_key("prequel");
        database.create_relationship("books", self_relationship).await.unwrap();
        database.create_index("books", key("series", &["sequel", "prequel"], Vec::new(), Vec::new())).await.unwrap();

        database.update_relationship("books", "sequel", one_way(Some("next"), None)).await.unwrap();

        assert_eq!(index_attributes(&database, "books", "series").await, ["next"], "{name}");
        assert_eq!(index_attributes(&database, "books", "_index_next").await, ["next"], "{name}");
        assert_eq!(index_attributes(&database, "books", "_index_prequel").await, ["prequel"], "{name}");
        if database.adapter().supports(Capability::SchemaIntrospection) {
            assert_eq!(schema_columns(&database, "books", "series").await, Some(vec!["next".to_owned()]), "{name}");
        }
    }
}

#[utopia_async::test]
async fn test_a_two_way_key_flipped_one_way_and_back_can_be_renamed() {
    for (name, adapter) in relationship_adapters().await {
        let database = library(adapter).await;
        let one_to_one = Relationship::one_to_one("authors").key("author").two_way(true).two_way_key("book");
        database.create_relationship("books", one_to_one).await.unwrap();
        database.update_relationship("books", "author", one_way(None, None)).await.unwrap();
        let two_way = relationship::Update { two_way: Some(true), ..relationship::Update::default() };
        database.update_relationship("books", "author", two_way).await.unwrap();

        let rename = relationship::Update { two_way_key: Some("x".to_owned()), ..relationship::Update::default() };
        database.update_relationship("books", "author", rename).await.unwrap();

        assert_eq!(relationship_of(&database, "books", "author").await.two_way_key.as_deref(), Some("x"), "{name}");
        assert_eq!(index_attributes(&database, "authors", "_index_x").await, ["x"], "{name}");
        assert!(index_of(&database, "authors", "_index_book").await.is_none(), "{name}");
    }
}

/// `ada` and `grace` in `authors` (`seedAuthors()`).
async fn seed_authors(database: &Database) {
    for (id, name) in [("ada", "Ada"), ("grace", "Grace")] {
        database.create_document("authors", doc(json!({"$id": id, "name": name}))).await.unwrap();
    }
}

#[utopia_async::test]
async fn test_a_unique_index_over_a_relationship_refuses_a_duplicate() {
    let rows =
        [("over two relationships", ["author", "editor"]), ("over a relationship and a string", ["author", "title"])];
    for (row, attributes) in rows {
        for (name, adapter) in relationship_adapters().await {
            let case = format!("{name} {row}");
            let database = library(adapter).await;
            database.create_relationship("books", Relationship::many_to_one("authors").key("author")).await.unwrap();
            let editor = Relationship::many_to_one("authors").key("editor").two_way_key("edited");
            database.create_relationship("books", editor).await.unwrap();
            database.create_index("books", unique("pair", &attributes)).await.unwrap();
            seed_authors(&database).await;
            for (id, title, author, editor) in [
                ("notes", "Notes", "ada", "grace"),
                ("letters", "Letters", "ada", "ada"),
                ("essays", "Notes", "grace", "grace"),
            ] {
                let book = doc(json!({"$id": id, "title": title, "author": author, "editor": editor}));
                database.create_document("books", book).await.unwrap();
            }

            let copy = doc(json!({"$id": "copy", "title": "Notes", "author": "ada", "editor": "grace"}));
            let error = database.create_document("books", copy).await.unwrap_err();

            assert!(error.is_a(Kind::Duplicate), "{case}: the refusal is a duplicate, got {error:?}");
        }
    }
}

#[utopia_async::test]
async fn test_an_index_on_a_relationship_without_a_column_is_refused() {
    let related =
        |key: &str| format!("Cannot index relationship \"{key}\": its value is stored on the related collection.");
    let junction =
        |key: &str| format!("Cannot index relationship \"{key}\": its value is stored in a junction collection.");
    let rows = [
        (
            "the child of a one-way relationship",
            Some(("authors", key("by_books", &["books"], Vec::new(), Vec::new()))),
            related("books"),
        ),
        (
            "a unique over the child of a one-way relationship",
            Some(("authors", unique("name_books", &["name", "books"]))),
            related("books"),
        ),
        (
            "the parent of a many-to-many",
            Some(("books", key("by_editors", &["editors"], Vec::new(), Vec::new()))),
            junction("editors"),
        ),
        (
            "a unique over the child of a many-to-many",
            Some(("authors", unique("edited_name", &["edited", "name"]))),
            junction("edited"),
        ),
        ("a new collection", None, junction("writers")),
    ];
    for (row, index, message) in rows {
        for (name, adapter) in relationship_adapters().await {
            let case = format!("{name} {row}");
            let database = library(adapter).await;
            let author = Relationship::many_to_one("authors").key("author").two_way_key("books");
            database.create_relationship("books", author).await.unwrap();
            let editors = Relationship::many_to_many("authors").two_way(true).key("editors").two_way_key("edited");
            database.create_relationship("books", editors).await.unwrap();
            let books = index_keys(&database, "books").await;
            let authors = index_keys(&database, "authors").await;

            let error = match index.clone() {
                Some((collection, index)) => database.create_index(collection, index).await.unwrap_err(),
                None => {
                    let writers = Attribute::relationship(
                        "writers",
                        Relationship::many_to_many("authors").two_way_key("shelves"),
                        RelationshipSide::Parent,
                    )
                    .unwrap();
                    let shelves = Collection::create(
                        "shelves",
                        "",
                        vec![Attribute::string("label", 64), writers],
                        vec![key("by_writers", &["label", "writers"], Vec::new(), Vec::new())],
                        None,
                        true,
                        Array::new(),
                    )
                    .unwrap();
                    database.create_collection(shelves).await.unwrap_err()
                }
            };

            assert_eq!((error.kind(), error.message()), (Kind::Index, message.as_str()), "{case}");
            assert_eq!(index_keys(&database, "books").await, books, "{case}");
            assert_eq!(index_keys(&database, "authors").await, authors, "{case}");
            assert!(
                database.silent(database.find_collection("shelves")).await.unwrap().is_none(),
                "{case}: a refused collection is not created"
            );
        }
    }
}

#[utopia_async::test]
async fn test_renaming_a_relationship_renames_it_in_the_user_indexes() {
    let many_to_one = Relationship::many_to_one("authors").two_way(true).key("author").two_way_key("books");
    let one_to_many = Relationship::one_to_many("books").two_way(true).key("books").two_way_key("author");
    let writer = relationship::Update { key: Some("writer".to_owned()), ..relationship::Update::default() };
    let two_way_writer =
        relationship::Update { two_way_key: Some("writer".to_owned()), ..relationship::Update::default() };
    let rows = [
        ("the key from the parent", "books", &many_to_one, "books", "author", &writer),
        ("the two-way key from the child", "books", &many_to_one, "authors", "books", &two_way_writer),
        ("the two-way key from the parent", "authors", &one_to_many, "authors", "books", &two_way_writer),
        ("the key from the child", "authors", &one_to_many, "books", "author", &writer),
    ];
    for (row, owner, relationship, collection, renamed, update) in rows {
        for (name, adapter) in relationship_adapters().await {
            let case = format!("{name} {row}");
            let database = library(adapter).await;
            database.create_relationship(owner, relationship.clone()).await.unwrap();
            database.create_index("books", unique("author_title", &["author", "title"])).await.unwrap();
            seed_authors(&database).await;

            database.update_relationship(collection, renamed, update.clone()).await.unwrap();

            assert_eq!(index_attributes(&database, "books", "author_title").await, ["writer", "title"], "{case}");
            if introspects(&database) {
                assert_eq!(
                    schema_columns(&database, "books", "author_title").await,
                    Some(owned(&["writer", "title"])),
                    "{case}: the engine's index follows the renamed column"
                );
            }
            let notes = doc(json!({"$id": "notes", "title": "Notes", "writer": "ada"}));
            database.create_document("books", notes).await.unwrap();
            let copy = doc(json!({"$id": "copy", "title": "Notes", "writer": "ada"}));
            let error = database.create_document("books", copy).await.unwrap_err();
            assert!(
                error.is_a(Kind::Duplicate),
                "{case}: the renamed unique index still refuses a duplicate, got {error:?}"
            );
        }
    }
}

#[utopia_async::test]
async fn test_a_user_index_with_the_relationship_prefix_follows_a_rename() {
    for (name, adapter) in relationship_adapters().await {
        let database = library(adapter).await;
        let author = Relationship::many_to_one("authors").two_way(true).key("author").two_way_key("books");
        database.create_relationship("books", author).await.unwrap();
        database
            .create_index("books", key("_index_custom", &["author", "title"], Vec::new(), Vec::new()))
            .await
            .unwrap();

        let rename = relationship::Update { key: Some("writer".to_owned()), ..relationship::Update::default() };
        database.update_relationship("books", "author", rename).await.unwrap();

        assert_eq!(index_attributes(&database, "books", "_index_custom").await, ["writer", "title"], "{name}");
        assert_eq!(index_attributes(&database, "books", "_index_writer").await, ["writer"], "{name}");
        if introspects(&database) {
            assert_eq!(
                schema_columns(&database, "books", "_index_custom").await,
                Some(owned(&["writer", "title"])),
                "{name}: the engine keeps the user index under its own name"
            );
            assert_eq!(schema_columns(&database, "books", "_index_writer").await, Some(owned(&["writer"])), "{name}");
        }

        database.delete_relationship("books", "writer").await.unwrap();

        assert!(!attribute_keys(&database, "books").await.contains(&"writer".to_owned()), "{name}");
    }
}

/// The columns the engine indexes under `key` in `people`, without the
/// tenant column shared tables lead with.
async fn held_columns(database: &Database, key: &str) -> Option<Vec<String>> {
    let indexes = database.schema_indexes(COLLECTION).await.unwrap();
    indexes
        .into_iter()
        .find(|index| index.name == key)
        .map(|index| index.columns.into_iter().filter(|column| column != storage::TENANT).collect())
}

#[cfg(feature = "postgres")]
#[utopia_async::test]
async fn test_deleting_an_attribute_rebuilds_its_shrunk_index_in_the_postgres_schema() {
    let schema = format!("shrink_pg_{}", std::process::id());
    for (name, shared) in [("postgres", false), ("postgres shared tables", true)] {
        let config = Config::postgres("localhost", 16432).user("root").password("password");
        let adapter = match Sql::connect(Engine::Postgres, config).await {
            Ok(adapter) => Arc::new(adapter) as Arc<dyn Adapter>,
            Err(error) => {
                eprintln!("skipping {name}: {}", error.message());
                return;
            }
        };
        let database = database_in(
            &schema,
            adapter,
            shared,
            vec![Attribute::string("status", 255), Attribute::string("name", 255)],
            vec![
                key("status_index", &["status"], Vec::new(), Vec::new()),
                key("status_name", &["status", "name"], Vec::new(), Vec::new()),
            ],
        )
        .await;

        database.delete_attribute(COLLECTION, "status").await.unwrap();

        assert_eq!(
            indexes(&database).await,
            expected(&[("status_name", &["name"])]),
            "{name}: the index over only the deleted attribute is dropped, the other narrowed"
        );
        assert_eq!(
            held_columns(&database, "status_name").await,
            Some(owned(&["name"])),
            "{name}: the engine holds the narrowed index rebuilt"
        );
        assert_eq!(
            held_columns(&database, "status_index").await,
            None,
            "{name}: the engine holds no index over the deleted attribute"
        );

        database.create_attribute(COLLECTION, Attribute::string("status", 255)).await.unwrap();
        database.create_index(COLLECTION, key("status_index", &["status"], Vec::new(), Vec::new())).await.unwrap();

        assert_eq!(
            indexes(&database).await,
            expected(&[("status_name", &["name"]), ("status_index", &["status"])]),
            "{name}: the dropped index can be created again over the attribute created again"
        );
        assert_eq!(
            held_columns(&database, "status_index").await,
            Some(owned(&["status"])),
            "{name}: the engine holds the index created again"
        );
        assert_eq!(
            held_columns(&database, "status_name").await,
            Some(owned(&["name"])),
            "{name}: the engine keeps the narrowed index"
        );

        let _ = database.delete(None).await;
    }
}

/// The user indexes MongoDB holds on `people`, with the fields they cover
/// (`listIndexes`): the Mongo adapter lists no schema indexes of its own.
#[cfg(feature = "mongo")]
async fn mongo_indexes(mongo: &utopia_database::adapter::mongo::Mongo, database: &Database) -> Shape {
    let collection = format!("{}_{COLLECTION}", database.namespace());
    let reply = mongo.driver().query(None, utopia_mongo::bson::doc! { "listIndexes": collection }, None).await.unwrap();
    let utopia_mongo::Reply::Document(reply) = reply else {
        panic!("listIndexes must answer with a cursor");
    };
    let batch = reply
        .get_document("cursor")
        .and_then(|cursor| cursor.get_array("firstBatch"))
        .expect("the cursor must hold its first batch");
    let mut held: Shape = batch
        .iter()
        .map(|index| index.as_document().expect("a listed index must be a document"))
        .map(|index| {
            let name = index.get_str("name").expect("a listed index must have a name").to_owned();
            let fields = index.get_document("key").expect("a listed index must have a key").keys().cloned().collect();
            (name, fields)
        })
        .filter(|(name, _)| !name.starts_with('_'))
        .collect();
    held.sort();
    held
}

#[cfg(feature = "mongo")]
#[utopia_async::test]
async fn test_deleting_an_attribute_rebuilds_its_shrunk_index_in_the_mongo_schema() {
    let schema = format!("shrink_mongo_{}", std::process::id());
    let mut config = utopia_mongo::Config::new(&schema, "localhost", 16717, "root", "password");
    config.connect_timeout = Some(5.0);
    let client = utopia_mongo::Client::new(config).expect("the settings are valid");
    let mongo = match utopia_database::adapter::mongo::Mongo::new(Arc::new(client)).await {
        Ok(mongo) => Arc::new(mongo),
        Err(error) => {
            eprintln!("skipping mongo: {}", error.message());
            return;
        }
    };
    let database = database_in(
        &schema,
        mongo.clone(),
        false,
        vec![Attribute::string("status", 255), Attribute::string("name", 255)],
        vec![
            key("status_index", &["status"], Vec::new(), Vec::new()),
            key("status_name", &["status", "name"], Vec::new(), Vec::new()),
        ],
    )
    .await;
    assert_eq!(
        mongo_indexes(&mongo, &database).await,
        expected(&[("status_index", &["status"]), ("status_name", &["status", "name"])]),
        "the engine holds both indexes before the delete"
    );

    database.delete_attribute(COLLECTION, "status").await.unwrap();

    let shrunk = expected(&[("status_name", &["name"])]);
    assert_eq!(
        indexes(&database).await,
        shrunk,
        "the index over only the deleted attribute is dropped, the other narrowed"
    );
    assert_eq!(
        mongo_indexes(&mongo, &database).await,
        shrunk,
        "the engine drops the emptied index and holds the narrowed one rebuilt"
    );

    let _ = database.delete(None).await;
}
