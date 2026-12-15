//! Tests of the schema area (collections, attributes, indexes,
//! relationships and the permissions write hook): on [`StubAdapter`] here,
//! on Memory in `memory`, on SQLite in `sqlite`, and on every engine in
//! `shrink`.

mod attributes;
mod collections;
mod indexes;
mod memory;
mod permissions;
mod relationships;
mod shrink;
#[cfg(feature = "sqlite")]
mod sqlite;
mod types;

use std::sync::{Arc, Mutex};

use super::testing::{Call, Reply, StubAdapter, uncached};
use super::{Database, METADATA};
use crate::attribute::Attribute;
use crate::collection::Collection;
use crate::document::{self, Document};
use crate::error::Error;
use crate::event::Event;
use crate::index::Index;
use crate::permission::Permission;
use crate::relationship::{self, Relationship};
use crate::role::Role;
use crate::value::{Array, ArrayKey, Str, Value};

type Extra = Arc<dyn Fn(&Call) -> Option<Reply> + Send + Sync>;

/// A database over a stub that stores collection definitions: it answers
/// `getDocument()` of the metadata collection from them and records (and
/// applies) the metadata writes (PHP's `setupCollection()` /
/// `metadataWrites`).
pub(super) struct Fixture {
    pub(super) adapter: Arc<StubAdapter>,
    pub(super) db: Database,
    pub(super) store: Arc<Mutex<Vec<Document>>>,
    pub(super) writes: Arc<Mutex<Vec<Document>>>,
    extra: Arc<Mutex<Option<Extra>>>,
}

impl Fixture {
    /// The fixture with `collections` stored.
    pub(super) fn new(collections: Vec<Document>) -> Self {
        let adapter = StubAdapter::new();
        let store = Arc::new(Mutex::new(collections));
        let writes = Arc::new(Mutex::new(Vec::new()));
        let extra: Arc<Mutex<Option<Extra>>> = Arc::new(Mutex::new(None));
        {
            let store = store.clone();
            let writes = writes.clone();
            let extra = extra.clone();
            adapter.on(move |call| {
                let handler = extra.lock().unwrap().clone();
                if let Some(handler) = handler
                    && let Some(reply) = handler(call)
                {
                    return Some(reply);
                }
                match call {
                    Call::GetDocument { collection, id, .. } if collection.id() == METADATA => {
                        let found = store.lock().unwrap().iter().find(|d| d.id() == id).cloned();
                        Some(Reply::Document(found.unwrap_or_else(Document::empty)))
                    }
                    Call::UpdateDocument { collection, id, document, .. } if collection.id() == METADATA => {
                        writes.lock().unwrap().push(document.clone());
                        let mut stored = store.lock().unwrap();
                        stored.retain(|d| d.id() != id);
                        stored.push(document.clone());
                        Some(Reply::Document(document.clone()))
                    }
                    Call::CreateDocument { collection, document } if collection.id() == METADATA => {
                        writes.lock().unwrap().push(document.clone());
                        store.lock().unwrap().push(document.clone());
                        Some(Reply::Document(document.clone()))
                    }
                    Call::DeleteDocument { collection, id } if collection.id() == METADATA => {
                        store.lock().unwrap().retain(|d| d.id() != id);
                        Some(Reply::Bool(true))
                    }
                    _ => None,
                }
            });
        }
        let db = uncached(adapter.clone());
        Fixture { adapter, db, store, writes, extra }
    }

    /// Answers calls with `handler` first (`None` falls through to the
    /// fixture's own answers).
    pub(super) fn on(&self, handler: impl Fn(&Call) -> Option<Reply> + Send + Sync + 'static) -> &Self {
        *self.extra.lock().unwrap() = Some(Arc::new(handler));
        self
    }

    /// The last metadata write, as a collection (`lastMetadataWrite()`).
    pub(super) fn last_write(&self) -> Collection {
        let write = self.writes.lock().unwrap().last().cloned().expect("no metadata was written");
        Collection::from_document(&write).expect("a collection")
    }

    /// The metadata writes so far.
    pub(super) fn write_count(&self) -> usize {
        self.writes.lock().unwrap().len()
    }

    /// The stored definition of `id`.
    pub(super) fn stored(&self, id: &str) -> Collection {
        let found = self.store.lock().unwrap().iter().find(|d| d.id() == id).cloned().expect("a stored collection");
        Collection::from_document(&found).expect("a collection")
    }

    /// The names of the adapter's calls so far.
    pub(super) fn methods(&self) -> Vec<&'static str> {
        self.adapter.calls().iter().map(Call::method).collect()
    }
}

/// The stored definition of a collection, as the metadata collection holds
/// it (`setupCollection()`'s document).
pub(super) fn definition(id: &str, attributes: Vec<Attribute>, indexes: Vec<Index>) -> Document {
    let key = |k: &'static str| ArrayKey::Str(Str::from_static(k));
    let mut metadata = Array::new();
    metadata.set(key(document::COLLECTION), Value::Str(Str::from(METADATA)));
    metadata.set(key(document::CREATED_AT), Value::Str(Str::from("2024-01-01T00:00:00.000+00:00")));
    metadata.set(key(document::UPDATED_AT), Value::Str(Str::from("2024-01-01T00:00:00.000+00:00")));
    let any = Role::any();
    let permissions =
        vec![Permission::read(&any), Permission::create(&any), Permission::update(&any), Permission::delete(&any)];
    Collection::create(id, id, attributes, indexes, Some(permissions), true, metadata).expect("a definition").into()
}

/// [`definition`] with a `$sequence` (junction collections are named after
/// it).
pub(super) fn sequenced(id: &str, sequence: &str, attributes: Vec<Attribute>, indexes: Vec<Index>) -> Document {
    let mut document = definition(id, attributes, indexes);
    document.set(document::SEQUENCE, Value::Str(Str::from(sequence))).expect("a sequence");
    document
}

/// A string value.
pub(super) fn text(value: &str) -> Value {
    Value::Str(Str::from(value))
}

/// The keys of attributes.
pub(super) fn keys(attributes: &[Attribute]) -> Vec<String> {
    attributes.iter().map(|a| a.key.clone()).collect()
}

/// The keys of indexes.
pub(super) fn index_keys(indexes: &[Index]) -> Vec<String> {
    indexes.iter().map(|i| i.key.clone()).collect()
}

/// The error's kind and message.
pub(super) fn describe(error: &Error) -> (crate::Kind, String) {
    (error.kind(), error.message().to_owned())
}

/// The collection `Indexes\ShrinkTest` shrinks the indexes of.
pub(super) const PEOPLE: &str = "people";

/// `ShrinkTest::database()`: `people` on `database` with `attributes` and
/// `indexes`, open to anyone, under the relationships hook.
pub(super) async fn people(database: &Database, attributes: Vec<Attribute>, indexes: Vec<Index>) {
    database
        .add_hook(super::Hook::Relationships(Arc::new(crate::hook::relationships::Relationships::default())))
        .unwrap();
    database.create_collection(people_definition(attributes, indexes)).await.unwrap();
}

/// The definition of `people`, open to anyone.
pub(super) fn people_definition(attributes: Vec<Attribute>, indexes: Vec<Index>) -> Collection {
    let any = Role::any();
    let permissions =
        vec![Permission::create(&any), Permission::read(&any), Permission::update(&any), Permission::delete(&any)];
    Collection::create(PEOPLE, "", attributes, indexes, Some(permissions), false, Array::new()).unwrap()
}

/// String attributes of size 64.
pub(super) fn strings(keys: &[&str]) -> Vec<Attribute> {
    keys.iter().map(|key| Attribute::string(*key, 64)).collect()
}

/// The keys of `people`'s user indexes (not starting with `_`), with
/// their attributes (`ShrinkTest::indexes()`).
pub(super) async fn shrunk(database: &Database) -> Vec<(String, Vec<String>)> {
    let definition = database.get_collection(PEOPLE).await.unwrap();
    definition
        .indexes()
        .unwrap()
        .iter()
        .filter(|index| !index.key.starts_with('_'))
        .map(|index| (index.key.clone(), index.attributes.clone()))
        .collect()
}

/// `authors` with a name.
pub(super) fn authors() -> Collection {
    Collection::create("authors", "", vec![Attribute::string("name", 64)], Vec::new(), None, true, Array::new())
        .unwrap()
}

/// `ShrinkTest::testAShrinkDispatchesNoIndexEvent()`'s collections:
/// `people` with a title, a name and a year, and `authors`.
pub(super) async fn heard_people(database: &Database) {
    people(
        database,
        vec![Attribute::string("title", 64), Attribute::string("name", 64), Attribute::integer("year")],
        Vec::new(),
    )
    .await;
    database.create_collection(authors()).await.unwrap();
}

/// What takes a column out of `people` in `ShrinkTest::operations()` and
/// `ShrinkTest::sharedOperations()`: the attribute it removes, its setup,
/// the operation itself and the event it is heard as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Operation {
    AttributeDelete,
    RelationshipDelete,
    CollectionDelete,
    OneWayFlip,
}

impl Operation {
    pub(super) const ALL: [Operation; 4] =
        [Operation::AttributeDelete, Operation::RelationshipDelete, Operation::CollectionDelete, Operation::OneWayFlip];

    pub(super) fn removed(self) -> &'static str {
        match self {
            Operation::AttributeDelete => "year",
            Operation::RelationshipDelete | Operation::CollectionDelete | Operation::OneWayFlip => "author",
        }
    }

    pub(super) fn event(self) -> Event {
        match self {
            Operation::AttributeDelete | Operation::RelationshipDelete => Event::AttributeDelete,
            Operation::CollectionDelete => Event::CollectionDelete,
            Operation::OneWayFlip => Event::AttributeUpdate,
        }
    }

    pub(super) async fn setup(self, database: &Database) {
        let (collection, relationship) = match self {
            Operation::AttributeDelete => return,
            Operation::RelationshipDelete | Operation::CollectionDelete => {
                (PEOPLE, Relationship::many_to_one("authors").two_way(true).key("author").two_way_key(PEOPLE))
            }
            Operation::OneWayFlip => {
                ("authors", Relationship::one_to_one(PEOPLE).two_way(true).key("person").two_way_key("author"))
            }
        };
        database.create_relationship(collection, relationship).await.unwrap();
    }

    pub(super) async fn run(self, database: &Database) {
        match self {
            Operation::AttributeDelete => database.delete_attribute(PEOPLE, "year").await.unwrap(),
            Operation::RelationshipDelete => database.delete_relationship(PEOPLE, "author").await.unwrap(),
            Operation::CollectionDelete => database.delete_collection("authors").await.unwrap(),
            Operation::OneWayFlip => {
                let flip = relationship::Update { two_way: Some(false), ..relationship::Update::default() };
                database.update_relationship("authors", "person", flip).await.unwrap();
            }
        }
    }
}

/// Indexes a shrink of `removed` shrinks (`shrunk`) and drops (`dropped`),
/// then a recorder of every event from here on.
pub(super) async fn listen_past_the_indexes(
    database: &Database,
    removed: &str,
) -> Arc<super::testing_memory::Recorder> {
    database
        .create_index(PEOPLE, Index::key("shrunk", ["title", removed], vec![Some(32), None], Vec::new()).unwrap())
        .await
        .unwrap();
    database
        .create_index(PEOPLE, Index::unique("dropped", [removed, "name"], vec![None, Some(32)], Vec::new()).unwrap())
        .await
        .unwrap();
    let recorder = super::testing_memory::Recorder::new();
    database.add_hook(super::Hook::lifecycle(recorder.clone())).unwrap();
    recorder
}

/// The operation `context` names shrank `shrunk`, dropped `dropped`, and
/// was heard as `heard` with no index event.
pub(super) async fn assert_no_index_event(
    database: &Database,
    recorder: &super::testing_memory::Recorder,
    heard: Event,
    context: &str,
) {
    let indexes = shrunk(database).await;
    assert!(indexes.contains(&("shrunk".to_owned(), vec!["title".to_owned()])), "{context}: {indexes:?}");
    assert!(indexes.iter().all(|(key, _)| key != "dropped"), "{context}: {indexes:?}");
    assert!(!recorder.received(heard).is_empty(), "{context}: the listener hears the operation itself");
    let index_events: Vec<Event> = recorder
        .kinds()
        .into_iter()
        .filter(|kind| {
            matches!(kind, Event::IndexCreate | Event::IndexesCreate | Event::IndexRename | Event::IndexDelete)
        })
        .collect();
    assert!(index_events.is_empty(), "{context}: {index_events:?}");
}
