//! PHP: `Indexes\ShrinkTest`. Deleting an attribute, a relationship or a
//! related collection, or flipping a relationship to one-way, shrinks the
//! indexes that name it in place, on Memory, SQLite and SQLite with shared
//! tables. PHP's `VerdictMemory`, its recording `Memory` and its `Database`
//! subclasses that fail or count the metadata writes are [`Intercepted`]
//! handlers, which see each call's arguments.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use utopia_query::OrderDirection;

use crate::adapter::Adapter;
use crate::adapter::memory::Memory;
use crate::adapter::sql::driver::Config;
use crate::adapter::sql::{Engine, Sql};
use crate::attribute::{self, Attribute};
use crate::capability::Capability;
use crate::collection::Collection;
use crate::database::attributes::write_attributes;
use crate::database::testing::{Call, Reply, block_on};
use crate::database::testing_intercepted::Intercepted;
use crate::database::testing_memory::Recorder;
use crate::database::{Database, Hook, METADATA};
use crate::document::{self, Document};
use crate::error::{Error, Kind, Result};
use crate::event::Event;
use crate::hook::relationships::Relationships;
use crate::index::Index;
use crate::permission::Permission;
use crate::relationship::{self, Relationship};
use crate::role::Role;
use crate::storage;
use crate::value::{Array, Str, Value};

const COLLECTION: &str = "people";
const ASC: Option<OrderDirection> = Some(OrderDirection::Asc);
const DESC: Option<OrderDirection> = Some(OrderDirection::Desc);

/// Index keys and their attributes, in the definition's order.
type Listed = Vec<(String, Vec<String>)>;

fn listed(indexes: &[(&str, &[&str])]) -> Listed {
    indexes.iter().map(|(key, attributes)| ((*key).to_owned(), names(attributes))).collect()
}

fn names(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|key| (*key).to_owned()).collect()
}

fn key(name: &str, attributes: &[&str], lengths: Vec<Option<i64>>, orders: Vec<Option<OrderDirection>>) -> Index {
    Index::key(name, attributes.iter().copied(), lengths, orders).expect("a key index")
}

fn unique(name: &str, attributes: &[&str], lengths: Vec<Option<i64>>, orders: Vec<Option<OrderDirection>>) -> Index {
    Index::unique(name, attributes.iter().copied(), lengths, orders).expect("a unique index")
}

fn strings(keys: &[&str]) -> Vec<Attribute> {
    keys.iter().map(|key| Attribute::string(*key, 64)).collect()
}

fn titled() -> Vec<Attribute> {
    vec![Attribute::string("title", 64), Attribute::string("name", 64), Attribute::integer("year")]
}

fn authors() -> Collection {
    Collection::create("authors", "", vec![Attribute::string("name", 64)], Vec::new(), None, true, Array::new())
        .expect("a collection")
}

fn person(id: &str, values: &[(&str, &str)]) -> Document {
    let mut person = Document::empty();
    person.set(document::ID, Value::Str(Str::from(id))).expect("an id");
    for (key, value) in values {
        person.set(*key, Value::Str(Str::from(*value))).expect("a value");
    }
    person
}

fn cache() -> Arc<utopia_cache::Cache> {
    Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)))
}

async fn sqlite() -> Arc<dyn Adapter> {
    Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.expect("SQLite"))
}

/// `adapters()`.
async fn adapters() -> Vec<(&'static str, Arc<dyn Adapter>, bool)> {
    vec![
        ("memory", Arc::new(Memory::new()), false),
        ("sqlite", sqlite().await, false),
        ("sqlite shared tables", sqlite().await, true),
    ]
}

/// `database()` given a database: `people` with `attributes` and
/// `indexes`, under tenant 1 when `shared`, with the relationships hook.
async fn prepare(database: Database, shared: bool, attributes: Vec<Attribute>, indexes: Vec<Index>) -> Database {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    database.authorization().add_role(&Role::any().to_string());
    database.set_database("shrink").set_namespace(&format!("shrink_{}", NEXT.fetch_add(1, Ordering::SeqCst)));
    if shared {
        database.set_shared_tables(true).set_tenant(Value::Int(1));
    }
    database.create(None).await.expect("the database is created");
    database.add_hook(Hook::Relationships(Arc::new(Relationships::default()))).expect("the hook is added");
    let any = Role::any();
    let permissions =
        vec![Permission::create(&any), Permission::read(&any), Permission::update(&any), Permission::delete(&any)];
    let people = Collection::create(COLLECTION, "", attributes, indexes, Some(permissions), false, Array::new())
        .expect("a collection");
    database.create_collection(people).await.expect("the collection is created");
    database
}

/// `database()` given an adapter.
async fn database(
    adapter: Arc<dyn Adapter>,
    shared: bool,
    attributes: Vec<Attribute>,
    indexes: Vec<Index>,
) -> Database {
    prepare(Database::new(adapter, cache()), shared, attributes, indexes).await
}

/// `indexes()`: the user indexes of `people`.
async fn indexes(database: &Database) -> Listed {
    let collection = database.get_collection(COLLECTION).await.expect("the collection");
    collection
        .indexes()
        .expect("indexes")
        .iter()
        .filter(|index| !index.key.starts_with('_'))
        .map(|index| (index.key.clone(), index.attributes.clone()))
        .collect()
}

/// `index()`.
async fn index(database: &Database, key: &str) -> Index {
    let collection = database.get_collection(COLLECTION).await.expect("the collection");
    let found = collection.indexes().expect("indexes").iter().find(|index| index.key == key).cloned();
    found.unwrap_or_else(|| panic!("the collection has no index {key}"))
}

/// `definitions()`: every index of `people`, as stored.
async fn definitions(database: &Database) -> Vec<Document> {
    let collection = database.get_collection(COLLECTION).await.expect("the collection");
    collection.indexes().expect("indexes").iter().map(Index::to_document).collect()
}

async fn attribute_keys(database: &Database) -> Vec<String> {
    let collection = database.get_collection(COLLECTION).await.expect("the collection");
    collection.attributes().expect("attributes").iter().map(|attribute| attribute.key.clone()).collect()
}

/// `assertSchema()`: the engine holds the indexes the definitions name.
async fn assert_schema(database: &Database, expected: &Listed, case: &str) {
    if !database.adapter().supports(Capability::SchemaIntrospection) {
        return;
    }
    let held: BTreeMap<String, Vec<String>> = database
        .schema_indexes(COLLECTION)
        .await
        .expect("the schema indexes")
        .into_iter()
        .filter(|index| !index.name.starts_with('_'))
        .map(|index| (index.name, index.columns.into_iter().filter(|column| column != storage::TENANT).collect()))
        .collect();
    let expected: BTreeMap<String, Vec<String>> = expected.iter().cloned().collect();
    assert_eq!(held, expected, "{case}: the engine holds the indexes the definitions name");
}

/// `forget()`: drops the column and its definition behind the database's
/// back, leaving the indexes that name it.
async fn forget(database: &Database, key: &str) {
    database.adapter().delete_attribute(COLLECTION, key).await.expect("the column is dropped");
    let stored = database
        .silent(database.get_document(METADATA, COLLECTION, Vec::new(), false))
        .await
        .expect("the stored definition");
    let mut definition = Collection::from_document(&stored).expect("a collection");
    let kept: Vec<Attribute> =
        definition.attributes().expect("attributes").iter().filter(|attribute| attribute.key != key).cloned().collect();
    write_attributes(&mut definition, &kept).expect("the attributes are written");
    database
        .silent(database.update_document(METADATA, COLLECTION, definition.into()))
        .await
        .expect("the definition is written");
}

/// `userIndexChanges()`: the user indexes of `people` the engine was told
/// to create or delete, in order.
fn user_index_changes(adapter: &Intercepted) -> Vec<String> {
    adapter
        .calls()
        .iter()
        .filter_map(|call| match call {
            Call::CreateIndex { collection, index } => Some(("create", collection, &index.key)),
            Call::DeleteIndex { collection, key } => Some(("delete", collection, key)),
            _ => None,
        })
        .filter(|(_, collection, key)| collection.as_str() == COLLECTION && !key.is_empty() && !key.starts_with('_'))
        .map(|(change, collection, key)| format!("{change} {collection}.{key}"))
        .collect()
}

/// How many collection definitions were written (PHP's `Database`
/// subclass counting `updateDocument()` of the metadata).
fn definition_writes(adapter: &Intercepted) -> usize {
    adapter
        .calls()
        .iter()
        .filter(|call| matches!(call, Call::UpdateDocument { collection, .. } if collection.id() == METADATA))
        .count()
}

/// Whether the call writes a collection definition without the attribute
/// `key`.
fn writes_definition_without(call: &Call, key: &str) -> bool {
    match call {
        Call::UpdateDocument { collection, document, .. } if collection.id() == METADATA => {
            Collection::from_document(document)
                .ok()
                .and_then(|definition| {
                    definition
                        .attributes()
                        .ok()
                        .map(|attributes| !attributes.iter().any(|attribute| attribute.key == key))
                })
                .unwrap_or(false)
        }
        _ => false,
    }
}

fn runtime(message: &str) -> Error {
    Error::new(Kind::Runtime, message)
}

fn is_index_event(event: &Event) -> bool {
    matches!(event, Event::IndexCreate | Event::IndexesCreate | Event::IndexRename | Event::IndexDelete)
}

/// `operations()`: what removes an attribute from the indexes of `people`.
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

    fn name(self) -> &'static str {
        match self {
            Operation::AttributeDelete => "attribute delete",
            Operation::RelationshipDelete => "relationship delete",
            Operation::CollectionDelete => "collection delete",
            Operation::OneWayFlip => "one-way flip",
        }
    }

    /// The attribute of `people` the operation removes.
    fn removed(self) -> &'static str {
        match self {
            Operation::AttributeDelete => "year",
            _ => "author",
        }
    }

    /// The event a listener hears from the operation.
    fn heard(self) -> Event {
        match self {
            Operation::AttributeDelete | Operation::RelationshipDelete => Event::AttributeDelete,
            Operation::CollectionDelete => Event::CollectionDelete,
            Operation::OneWayFlip => Event::AttributeUpdate,
        }
    }

    async fn setup(self, database: &Database) -> Result<()> {
        match self {
            Operation::AttributeDelete => Ok(()),
            Operation::RelationshipDelete | Operation::CollectionDelete => {
                let relationship =
                    Relationship::many_to_one("authors").two_way(true).key("author").two_way_key(COLLECTION);
                database.create_relationship(COLLECTION, relationship).await.map(|_| ())
            }
            Operation::OneWayFlip => {
                let relationship =
                    Relationship::one_to_one(COLLECTION).two_way(true).key("person").two_way_key("author");
                database.create_relationship("authors", relationship).await.map(|_| ())
            }
        }
    }

    async fn run(self, database: &Database) -> Result<()> {
        match self {
            Operation::AttributeDelete => database.delete_attribute(COLLECTION, "year").await,
            Operation::RelationshipDelete => database.delete_relationship(COLLECTION, "author").await,
            Operation::CollectionDelete => database.delete_collection("authors").await,
            Operation::OneWayFlip => {
                let update = relationship::Update { two_way: Some(false), ..Default::default() };
                database.update_relationship("authors", "person", update).await.map(|_| ())
            }
        }
    }
}

/// `people` with `shrunk` and the unique `dropped`, both naming the
/// operation's attribute, after the operation's setup.
async fn shrinkable(database: &Database, operation: Operation, case: &str) {
    database.create_collection(authors()).await.expect(case);
    operation.setup(database).await.expect(case);
    let removed = operation.removed();
    database
        .create_index(COLLECTION, key("shrunk", &["title", removed], vec![Some(32), None], Vec::new()))
        .await
        .expect(case);
    database
        .create_index(COLLECTION, unique("dropped", &[removed, "name"], vec![None, Some(32)], Vec::new()))
        .await
        .expect(case);
}

#[test]
fn an_index_is_shrunk_in_place_keeping_the_lengths_and_orders_of_the_rest_or_dropped_when_emptied() {
    block_on(async {
        for (case, adapter, shared) in adapters().await {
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

            database.delete_attribute(COLLECTION, "b").await.expect(case);

            let mut expected =
                listed(&[("first", &["c"]), ("triple", &["a", "c"]), ("mixed", &["c"]), ("last", &["a"])]);
            assert_eq!(
                indexes(&database).await,
                expected,
                "{case}: the shrunk index keeps its position, the emptied one is dropped, the case is ignored"
            );
            let triple = index(&database, "triple").await;
            assert_eq!((triple.lengths, triple.orders), (vec![Some(16), Some(8)], vec![ASC, ASC]), "{case}");
            let mixed = index(&database, "mixed").await;
            assert_eq!((mixed.lengths, mixed.orders), (vec![Some(32)], vec![ASC]), "{case}");
            assert_schema(&database, &expected, case).await;
            let update = attribute::Update { size: Some(128), ..Default::default() };
            let updated = database.update_attribute(COLLECTION, "c", update).await.expect(case);
            assert_eq!(updated.size, Some(128), "{case}: no index left behind blocks an update");

            database.create_index(COLLECTION, key("solo", &["c", "a"], Vec::new(), Vec::new())).await.expect(case);

            expected.push(("solo".to_owned(), names(&["c", "a"])));
            assert_eq!(indexes(&database).await, expected, "{case}: the key of the emptied index can be reused");
            assert_schema(&database, &expected, case).await;
        }
    });
}

/// `duplicates()`.
fn duplicates() -> Vec<(&'static str, Vec<Index>, Listed)> {
    vec![
        (
            "shrunk onto another",
            vec![key("pair", &["a", "b"], Vec::new(), vec![ASC, DESC]), key("single", &["b"], Vec::new(), vec![DESC])],
            listed(&[("single", &["b"])]),
        ),
        (
            "missing orders against ascending",
            vec![key("pair", &["a", "b"], Vec::new(), Vec::new()), key("single", &["b"], Vec::new(), vec![ASC])],
            listed(&[("single", &["b"])]),
        ),
        (
            "null orders against ascending",
            vec![key("pair", &["a", "b"], Vec::new(), vec![None, None]), key("single", &["b"], Vec::new(), vec![ASC])],
            listed(&[("single", &["b"])]),
        ),
        (
            "ascending against missing orders",
            vec![key("pair", &["a", "b"], Vec::new(), vec![ASC, ASC]), key("single", &["b"], Vec::new(), Vec::new())],
            listed(&[("single", &["b"])]),
        ),
        (
            "two shrunk onto each other",
            vec![
                key("first", &["a", "b"], Vec::new(), vec![DESC, ASC]),
                key("second", &["a", "b"], Vec::new(), Vec::new()),
            ],
            listed(&[("first", &["b"])]),
        ),
        (
            "another type is kept",
            vec![key("pair", &["a", "b"], Vec::new(), Vec::new()), unique("single", &["b"], Vec::new(), Vec::new())],
            listed(&[("pair", &["b"]), ("single", &["b"])]),
        ),
    ]
}

#[test]
fn a_shrunk_index_identical_to_another_of_its_type_is_dropped() {
    block_on(async {
        for (row, row_indexes, expected) in duplicates() {
            for (adapter_name, adapter, shared) in adapters().await {
                let case = format!("{adapter_name}, {row}");
                let database = database(adapter, shared, strings(&["a", "b"]), row_indexes.clone()).await;

                database.delete_attribute(COLLECTION, "a").await.expect(&case);

                assert_eq!(
                    indexes(&database).await,
                    expected,
                    "{case}: a missing order is the same as ascending, another type is no duplicate"
                );
                assert_schema(&database, &expected, &case).await;
            }
        }
    });
}

#[test]
fn a_shrunk_full_column_index_is_kept_beside_a_prefix_index_where_identical_indexes_are_allowed() {
    block_on(async {
        for (case, adapter, shared) in adapters().await {
            let database = database(
                adapter,
                shared,
                strings(&["a", "b"]),
                vec![
                    key("pair", &["a", "b"], Vec::new(), Vec::new()),
                    key("prefix", &["b"], vec![Some(8)], Vec::new()),
                ],
            )
            .await;

            database.delete_attribute(COLLECTION, "a").await.expect(case);

            let expected = if database.adapter().supports(Capability::IndexIdentical) {
                listed(&[("pair", &["b"]), ("prefix", &["b"])])
            } else {
                listed(&[("prefix", &["b"])])
            };
            assert_eq!(
                indexes(&database).await,
                expected,
                "{case}: a full column index differs from a prefix index only where the engine tells them apart"
            );
            assert_eq!(index(&database, "prefix").await.lengths, vec![Some(8)], "{case}");
            assert_schema(&database, &expected, case).await;
        }
    });
}

#[test]
fn a_unique_index_losing_an_attribute_is_dropped_over_duplicate_data_while_a_key_index_shrinks() {
    block_on(async {
        for (case, adapter, shared) in adapters().await {
            let database = database(
                adapter,
                shared,
                strings(&["a", "b"]),
                vec![
                    key("first", &["b"], Vec::new(), vec![DESC]),
                    unique("pair", &["a", "b"], Vec::new(), Vec::new()),
                    key("last", &["a", "b"], Vec::new(), Vec::new()),
                ],
            )
            .await;
            database.create_document(COLLECTION, person("ada", &[("a", "one"), ("b", "same")])).await.expect(case);
            database.create_document(COLLECTION, person("grace", &[("a", "two"), ("b", "same")])).await.expect(case);

            database.delete_attribute(COLLECTION, "a").await.expect(case);

            assert_eq!(attribute_keys(&database).await, names(&["b"]), "{case}");
            let expected = listed(&[("first", &["b"]), ("last", &["b"])]);
            assert_eq!(indexes(&database).await, expected, "{case}: a unique index is dropped, never shrunk");
            assert_schema(&database, &expected, case).await;
            database.create_document(COLLECTION, person("linus", &[("b", "same")])).await.expect(case);
            assert_eq!(
                database.count(COLLECTION, Vec::new(), None).await.expect(case),
                3,
                "{case}: no unique index is left on the rest"
            );
        }
    });
}

#[test]
fn deleting_an_object_attribute_removes_the_paths_under_it_whatever_their_case() {
    block_on(async {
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
            listed(&[
                ("by_city", &["profile.city", "name"]),
                ("by_country", &["Profile.country"]),
                ("by_profile_name", &["profile.name"]),
            ]),
            "a path into a declared object stays"
        );

        database.delete_attribute(COLLECTION, "profile").await.unwrap();

        assert_eq!(
            indexes(&database).await,
            listed(&[("by_city", &["name"]), ("by_profile_name", &["profile.name"])]),
            "an attribute whose own key has the dotted prefix stays"
        );
        assert_eq!(index(&database, "by_city").await.orders, vec![ASC]);
    });
}

#[test]
fn an_index_on_an_undeclared_attribute_outlives_the_delete_of_another() {
    block_on(async {
        for (case, adapter, shared) in adapters().await {
            let database = database(
                adapter,
                shared,
                strings(&["a", "b", "ghost"]),
                vec![
                    unique("pair", &["a", "ghost"], Vec::new(), Vec::new()),
                    key("created", &[document::CREATED_AT, "b"], Vec::new(), Vec::new()),
                ],
            )
            .await;
            forget(&database, "ghost").await;

            database.delete_attribute(COLLECTION, "b").await.expect(case);

            assert_eq!(
                indexes(&database).await,
                listed(&[("pair", &["a", "ghost"]), ("created", &[document::CREATED_AT])]),
                "{case}: only the deleted attribute leaves an index"
            );
        }
    });
}

#[test]
fn a_shrink_dispatches_no_index_event() {
    block_on(async {
        for operation in Operation::ALL {
            for (adapter_name, adapter, shared) in adapters().await {
                let case = format!("{adapter_name}, {}", operation.name());
                let database = database(adapter, shared, titled(), Vec::new()).await;
                shrinkable(&database, operation, &case).await;
                let recorder = Recorder::new();
                database.add_hook(Hook::lifecycle(recorder.clone())).expect(&case);

                operation.run(&database).await.expect(&case);

                assert_eq!(index(&database, "shrunk").await.attributes, names(&["title"]), "{case}");
                assert!(!indexes(&database).await.iter().any(|(key, _)| key == "dropped"), "{case}");
                assert!(
                    !recorder.received(operation.heard()).is_empty(),
                    "{case}: the listener hears the operation itself"
                );
                let index_events: Vec<Event> = recorder.kinds().into_iter().filter(is_index_event).collect();
                assert_eq!(index_events, Vec::<Event>::new(), "{case}");
            }
        }
    });
}

#[test]
fn a_shrink_writes_each_definition_only_with_the_operation() {
    block_on(async {
        for (operation, expected) in
            [(Operation::AttributeDelete, 1), (Operation::RelationshipDelete, 2), (Operation::CollectionDelete, 2)]
        {
            let case = operation.name();
            let adapter = Intercepted::new();
            let database = database(adapter.clone(), false, titled(), Vec::new()).await;
            shrinkable(&database, operation, case).await;
            adapter.clear_calls();

            operation.run(&database).await.expect(case);

            assert_eq!(index(&database, "shrunk").await.attributes, names(&["title"]), "{case}");
            assert_eq!(
                definition_writes(&adapter),
                expected,
                "{case}: the shrunk index lists go into the definitions the operation writes"
            );
        }
    });
}

#[test]
fn only_a_one_way_flip_leaves_the_index_another_tenant_lists_in_the_shared_table() {
    block_on(async {
        for operation in Operation::ALL {
            let case = operation.name();
            let expected = if operation == Operation::OneWayFlip {
                names(&["delete people.own", "create people.own"])
            } else {
                names(&["delete people.listed", "delete people.own", "create people.own"])
            };
            let removed = operation.removed();
            let adapter = Intercepted::new();
            let database = database(adapter.clone(), true, titled(), Vec::new()).await;
            for tenant in [2, 1] {
                database.set_tenant(Value::Int(tenant));
                if tenant == 2 {
                    let people = Collection::create(COLLECTION, "", titled(), Vec::new(), None, false, Array::new())
                        .expect("a collection");
                    database.create_collection(people).await.expect(case);
                }
                database.create_collection(authors()).await.expect(case);
                operation.setup(&database).await.expect(case);
                database
                    .create_index(COLLECTION, unique("listed", &[removed, "name"], vec![None, Some(32)], Vec::new()))
                    .await
                    .expect(case);
                if tenant == 1 {
                    database
                        .create_index(COLLECTION, key("own", &["title", removed], vec![Some(32), None], Vec::new()))
                        .await
                        .expect(case);
                }
            }
            adapter.clear_calls();

            operation.run(&database).await.expect(case);

            assert_eq!(
                indexes(&database).await,
                listed(&[("own", &["title"])]),
                "{case}: the definition of the tenant shrinks as it does without shared tables"
            );
            assert_eq!(
                user_index_changes(&adapter),
                expected,
                "{case}: a flip keeps the column, so the index tenant 2 lists stays in the engine; a column drop \
                 removes the column for every tenant, so its indexes go as on deleteIndex"
            );
            database.set_tenant(Value::Int(2));
            assert_eq!(index(&database, "listed").await.attributes, names(&[removed, "name"]), "{case}");
        }
    });
}

#[test]
fn a_one_way_flip_on_a_definition_without_a_tenant_drops_the_engine_index() {
    block_on(async {
        let adapter = Intercepted::new();
        let database = Database::new(adapter.clone(), cache());
        database.set_shared_tables(true).set_tenant(Value::Null);
        let database = prepare(database, false, strings(&["name"]), Vec::new()).await;
        database.create_collection(authors()).await.unwrap();
        let relationship = Relationship::one_to_one(COLLECTION).two_way(true).key("person").two_way_key("author");
        database.create_relationship("authors", relationship).await.unwrap();
        database
            .create_index(COLLECTION, unique("listed", &["author", "name"], vec![None, Some(32)], Vec::new()))
            .await
            .unwrap();
        database.set_tenant(Value::Int(1));
        adapter.clear_calls();

        let update = relationship::Update { two_way: Some(false), ..Default::default() };
        database.update_relationship("authors", "person", update).await.unwrap();

        assert_eq!(indexes(&database).await, Listed::new());
        assert_eq!(
            user_index_changes(&adapter),
            names(&["delete people.listed"]),
            "the definition read under tenant 1 is its own, not another tenant's"
        );
    });
}

#[test]
fn a_failed_delete_restores_every_index_in_order_and_keeps_the_attribute() {
    block_on(async {
        for (failing, value) in
            [("createIndex", Some("one")), ("deleteAttribute", Some("one")), ("updateDocument", None)]
        {
            let failure = runtime(&format!("{failing} failed"));
            let adapter = Intercepted::new();
            let database = database(
                adapter.clone(),
                false,
                strings(&["a", "b", "c"]),
                vec![
                    key("first", &["c"], Vec::new(), Vec::new()),
                    unique("pair", &["a", "b"], vec![Some(16), Some(32)], vec![DESC, ASC]),
                    key("solo", &["a"], Vec::new(), vec![DESC]),
                    key("refused", &["a", "b"], Vec::new(), Vec::new()),
                    key("last", &["b"], Vec::new(), vec![DESC]),
                ],
            )
            .await;
            database
                .create_document(COLLECTION, person("ada", &[("a", "one"), ("b", "same"), ("c", "kept")]))
                .await
                .expect(failing);
            let stored = definitions(&database).await;
            let armed = AtomicBool::new(true);
            let thrown = failure.clone();
            adapter.on(move |call| {
                let fails = match failing {
                    "updateDocument" => writes_definition_without(call, "a"),
                    method => call.method() == method && armed.swap(false, Ordering::SeqCst),
                };
                fails.then(|| Reply::Error(thrown.clone()))
            });

            let error = database.delete_attribute(COLLECTION, "a").await.expect_err("the delete must fail");

            let reached = if error.is_a(Kind::Database) { error.previous() } else { Some(&error) };
            assert_eq!(
                reached.map(|reached| (reached.kind(), reached.message())),
                Some((failure.kind(), failure.message())),
                "{failing}: the failure reaches the caller: {}",
                error.message()
            );
            adapter.off();
            assert_eq!(attribute_keys(&database).await, names(&["a", "b", "c"]), "{failing}");
            assert_eq!(definitions(&database).await, stored, "{failing}: every index is restored in its place");
            let ada = database.get_document(COLLECTION, "ada", Vec::new(), false).await.expect(failing);
            assert_eq!(
                ada.get("a"),
                value.map(|value| Value::Str(Str::from(value))).as_ref(),
                "{failing}: a column dropped before the failure is recreated empty"
            );
        }
    });
}

#[test]
fn a_failed_restore_is_reported_as_an_incomplete_rollback() {
    block_on(async {
        let adapter = Intercepted::new();
        let database = database(
            adapter.clone(),
            false,
            strings(&["a", "x"]),
            vec![key("pair", &["a", "x"], Vec::new(), Vec::new())],
        )
        .await;
        adapter.on(|call| {
            matches!(call, Call::CreateIndex { .. }).then(|| Reply::Error(runtime("the engine refused the index")))
        });

        let error = database.delete_attribute(COLLECTION, "x").await.expect_err("the delete must fail");

        assert!(error.is_a(Kind::Database), "{error:?}");
        assert!(error.message().contains("rollback incomplete"), "{}", error.message());
    });
}

#[test]
fn a_failed_restore_after_a_failed_column_recreate_reports_both() {
    block_on(async {
        let adapter = Intercepted::new();
        let database = database(
            adapter.clone(),
            false,
            strings(&["a", "x"]),
            vec![key("pair", &["a", "x"], Vec::new(), Vec::new())],
        )
        .await;
        let created = AtomicUsize::new(0);
        adapter.on(move |call| {
            let failure = match call {
                _ if writes_definition_without(call, "x") => "the definition could not be written",
                Call::CreateIndex { .. } if created.fetch_add(1, Ordering::SeqCst) > 0 => {
                    "the index could not be restored"
                }
                Call::CreateAttribute { .. } => "the column could not be recreated",
                _ => return None,
            };
            Some(Reply::Error(runtime(failure)))
        });

        let error = database.delete_attribute(COLLECTION, "x").await.expect_err("the delete must fail");

        assert!(error.is_a(Kind::Database), "{error:?}");
        assert!(error.message().contains("the index could not be restored"), "{}", error.message());
        assert!(error.message().contains("the column could not be recreated"), "{}", error.message());
    });
}

#[test]
fn an_index_the_engine_no_longer_holds_is_shrunk() {
    block_on(async {
        let adapter = Intercepted::new();
        let database = database(
            adapter.clone(),
            false,
            strings(&["a", "b"]),
            vec![key("gone", &["a", "b"], Vec::new(), Vec::new())],
        )
        .await;
        let armed = AtomicBool::new(true);
        adapter.on(move |call| {
            (matches!(call, Call::DeleteIndex { .. }) && armed.swap(false, Ordering::SeqCst))
                .then(|| Reply::Error(Error::not_found("Index not found")))
        });

        database.delete_attribute(COLLECTION, "b").await.unwrap();

        assert_eq!(indexes(&database).await, listed(&[("gone", &["a"])]));
    });
}
