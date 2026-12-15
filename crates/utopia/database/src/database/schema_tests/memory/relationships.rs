//! PHP: `Relationships\RelationshipSchemaTest`: its Memory cases, its
//! cases across Memory and SQLite (`adapters()`, `acrossAdapters()`), and
//! the Memory versions of the stub tests that needed integer sequences.
//!
//! PHP's anonymous `Memory` and `Database` subclasses that fail or record a
//! call become [`Intercepted`] handlers on the engine call the overridden
//! method makes; a failing `purgeCachedCollection()` becomes a failing
//! [`ObservedCache`].

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use utopia_query::OrderDirection;

use super::{attribute_keys, collection, index_keys, memory};
use crate::adapter::sql::{self, Sql};
use crate::attribute::{self, Attribute};
use crate::capability::Capability;
use crate::collection::Collection;
use crate::database::fixtures::ObservedCache;
use crate::database::testing::{Call, Reply, block_on};
use crate::database::testing_intercepted::Intercepted;
use crate::database::testing_memory::database_on;
use crate::database::{Database, Hook, METADATA};
use crate::document::{self, Document};
use crate::error::{Error, Kind, Result};
use crate::hook::relationships::Relationships;
use crate::index::Index;
use crate::permission::Permission;
use crate::relationship::{Relationship, RelationshipSide, RelationshipType, Update};
use crate::role::Role;
use crate::value::{Array, Str, Value};

const RELATIONSHIP_PREFIX: &str = "_index_";

/// The engines PHP's `adapters()` provider runs a case on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Engine {
    Memory,
    Sqlite,
}

const ENGINES: [Engine; 2] = [Engine::Memory, Engine::Sqlite];

/// `database($adapter())`: `books` and `authors` with the relationships
/// hook, on `engine`.
async fn database(engine: Engine) -> Database {
    match engine {
        Engine::Memory => library().await.1,
        Engine::Sqlite => {
            let adapter = Sql::connect(sql::Engine::Sqlite, sql::driver::Config::memory()).await.expect("SQLite");
            let database = database_on(Arc::new(adapter), "relationship_schema").await;
            prepare(&database).await;
            database
        }
    }
}

/// `books` and `authors` with the relationships hook (`prepare()`).
async fn library() -> (Arc<Intercepted>, Database) {
    let (adapter, database) = memory().await;
    prepare(&database).await;
    (adapter, database)
}

async fn prepare(database: &Database) {
    database.add_hook(Hook::Relationships(Arc::new(Relationships::default()))).unwrap();
    let any = Role::any();
    let permissions =
        vec![Permission::create(&any), Permission::read(&any), Permission::update(&any), Permission::delete(&any)];
    for (id, attribute) in [("books", "title"), ("authors", "name")] {
        let definition = Collection::create(
            id,
            "",
            vec![Attribute::string(attribute, 64)],
            Vec::new(),
            Some(permissions.clone()),
            true,
            Array::new(),
        )
        .unwrap();
        database.create_collection(definition).await.unwrap();
    }
}

fn many_to_one() -> Relationship {
    Relationship::many_to_one("authors").two_way(true).key("author").two_way_key("books")
}

async fn relationship(db: &Database, collection: &str, key: &str) -> Relationship {
    db.get_collection(collection)
        .await
        .unwrap()
        .attributes()
        .unwrap()
        .iter()
        .find(|a| a.key == key)
        .and_then(|a| a.relationship.clone())
        .unwrap_or_else(|| panic!("{collection} has no relationship {key}"))
}

async fn index(db: &Database, collection: &str, key: &str) -> Option<Index> {
    db.get_collection(collection).await.unwrap().indexes().unwrap().iter().find(|i| i.key == key).cloned()
}

fn rename(key: &str) -> Update {
    Update { key: Some(key.to_owned()), ..Update::default() }
}

fn doc(pairs: &[(&str, &str)]) -> Document {
    let mut document = Document::empty();
    for (key, value) in pairs {
        document.set(*key, Value::Str(Str::from(*value))).unwrap();
    }
    document
}

fn runtime(message: &str) -> Error {
    Error::new(Kind::Runtime, message)
}

/// The attributes of the index `key`, which must exist
/// (`indexAttributes()`).
async fn index_attributes(database: &Database, collection: &str, key: &str) -> Vec<String> {
    index(database, collection, key).await.unwrap_or_else(|| panic!("{collection} has no index {key}")).attributes
}

/// The indexes as stored, in order (`indexDefinitions()`).
async fn index_definitions(database: &Database, collection: &str) -> Vec<Index> {
    database.get_collection(collection).await.unwrap().indexes().unwrap().to_vec()
}

/// The generated relationship indexes and their attributes, by key
/// (`relationshipIndexes()`).
async fn relationship_indexes(database: &Database, collection: &str) -> BTreeMap<String, Vec<String>> {
    index_definitions(database, collection)
        .await
        .into_iter()
        .filter(|index| index.key.starts_with(RELATIONSHIP_PREFIX))
        .map(|index| (index.key, index.attributes))
        .collect()
}

/// The names of the indexes the engine holds, sorted (`schemaIndexIds()`).
async fn schema_index_ids(database: &Database, collection: &str) -> Vec<String> {
    let mut ids: Vec<String> =
        database.schema_indexes(collection).await.unwrap().into_iter().map(|index| index.name).collect();
    ids.sort();
    ids
}

/// The columns of the engine's index `key`, `None` when the engine holds
/// none (`schemaColumns()`).
async fn schema_columns(database: &Database, collection: &str, key: &str) -> Option<Vec<String>> {
    database
        .schema_indexes(collection)
        .await
        .unwrap()
        .into_iter()
        .find(|index| index.name == key)
        .map(|index| index.columns)
}

/// The engine's generated relationship indexes and their columns, by name
/// (`relationshipSchemaIndexes()`).
async fn relationship_schema_indexes(database: &Database, collection: &str) -> BTreeMap<String, Vec<String>> {
    database
        .schema_indexes(collection)
        .await
        .unwrap()
        .into_iter()
        .filter(|index| index.name.starts_with(RELATIONSHIP_PREFIX))
        .map(|index| (index.name, index.columns))
        .collect()
}

/// `ada` and `grace` (`seedAuthors()`).
async fn seed_authors(database: &Database) {
    for (id, name) in [("ada", "Ada"), ("grace", "Grace")] {
        database.create_document("authors", doc(&[(document::ID, id), ("name", name)])).await.unwrap();
    }
}

/// The change is refused as a duplicate (`assertDuplicateRefused()`).
fn assert_duplicate_refused<T: std::fmt::Debug>(case: &str, change: Result<T>) {
    match change {
        Ok(value) => panic!("{case}: a duplicate must be refused, got {value:?}"),
        Err(error) => assert!(
            error.is_a(Kind::Duplicate),
            "{case}: the refusal is a duplicate, got {:?}: {}",
            error.kind(),
            error.message()
        ),
    }
}

fn one_to_one_library() -> Relationship {
    Relationship::one_to_one("authors").two_way(true).key("library").two_way_key("owner")
}

fn one_to_one_author() -> Relationship {
    Relationship::one_to_one("authors").two_way(true).key("author").two_way_key("book")
}

fn many_to_many_writers() -> Relationship {
    Relationship::many_to_many("authors").two_way(true).key("writers").two_way_key("works")
}

fn desc() -> Option<OrderDirection> {
    Some(OrderDirection::Desc)
}

fn asc() -> Option<OrderDirection> {
    Some(OrderDirection::Asc)
}

/// `_<books sequence>_<authors sequence>` (`junction()`).
async fn junction(database: &Database) -> String {
    let sequence = |collection: Collection| collection.sequence().map(crate::value::to_text).unwrap();
    let books = sequence(database.get_collection("books").await.unwrap());
    let authors = sequence(database.get_collection("authors").await.unwrap());
    format!("_{books}_{authors}")
}

/// The attribute keys of each definition, as the metadata collection
/// holds them, so a handler can tell which attribute a definition write
/// replaces (`replacedAttribute()`).
struct Definitions(Mutex<BTreeMap<String, Vec<String>>>);

impl Definitions {
    async fn of(database: &Database, collections: &[&str]) -> Arc<Self> {
        let mut stored = BTreeMap::new();
        for collection in collections {
            stored.insert((*collection).to_owned(), attribute_keys(database, collection).await);
        }
        Arc::new(Definitions(Mutex::new(stored)))
    }

    /// The key of the one stored attribute `definition` replaces in the
    /// stored definition `id`, or `None` when the write adds, removes or
    /// renames no attribute.
    fn replaced(&self, id: &str, definition: &Document) -> Option<String> {
        let written = written_keys(definition);
        let stored = self.0.lock().unwrap();
        let stored = stored.get(id)?;
        if stored.len() != written.len() {
            return None;
        }
        stored.iter().find(|key| !written.contains(key)).cloned()
    }

    /// Records the definition `id` the engine now holds.
    fn write(&self, id: &str, definition: &Document) {
        self.0.lock().unwrap().insert(id.to_owned(), written_keys(definition));
    }
}

fn written_keys(definition: &Document) -> Vec<String> {
    Collection::from_document(definition)
        .ok()
        .and_then(|collection| {
            collection
                .attributes()
                .ok()
                .map(|attributes| attributes.iter().map(|attribute| attribute.key.clone()).collect())
        })
        .unwrap_or_default()
}

#[test]
fn creating_a_many_to_one_relationship_stores_both_sides_and_its_index() {
    block_on(async {
        let (_, db) = library().await;
        let created = db.create_relationship("books", many_to_one()).await.unwrap();
        assert_eq!(created, many_to_one());
        assert_eq!(attribute_keys(&db, "books").await, ["title", "author"]);
        assert_eq!(attribute_keys(&db, "authors").await, ["name", "books"]);
        assert_eq!(index(&db, "books", "_index_author").await.unwrap().attributes, ["author"]);
        assert_eq!(relationship(&db, "authors", "books").await.two_way_key.as_deref(), Some("author"));
    });
}

#[test]
fn renaming_a_relationship_whose_index_is_gone_keeps_the_old_key() {
    block_on(async {
        let (_, db) = library().await;
        db.create_relationship("books", many_to_one()).await.unwrap();
        db.delete_index("books", "_index_author").await.unwrap();
        let error = db.update_relationship("books", "author", rename("writer")).await.unwrap_err();
        assert_eq!(error.message(), "Failed to update relationship indexes for 'author': Index not found");
        assert!(error.previous().is_some_and(|p| p.is_a(Kind::NotFound)));
        let keys = attribute_keys(&db, "books").await;
        assert!(keys.contains(&"author".to_owned()) && !keys.contains(&"writer".to_owned()));
        assert_eq!(relationship(&db, "authors", "books").await.two_way_key.as_deref(), Some("author"));
    });
}

#[test]
fn indexes_of_the_metadata_collection_cannot_be_renamed() {
    block_on(async {
        let (_, db) = library().await;
        let error = db.rename_index(METADATA, "_key_title", "renamed").await.unwrap_err();
        assert_eq!((error.kind(), error.message()), (Kind::NotFound, "Index not found"));
        let error = db.rename_index("books", "missing", "renamed").await.unwrap_err();
        assert_eq!((error.kind(), error.message()), (Kind::NotFound, "Index not found"));
    });
}

#[test]
fn a_failed_second_index_rename_reverses_the_first_and_the_definitions() {
    block_on(async {
        let (_, db) = library().await;
        let one_to_one = Relationship::one_to_one("authors").two_way(true).key("library").two_way_key("owner");
        db.create_relationship("books", one_to_one).await.unwrap();
        db.delete_index("authors", "_index_owner").await.unwrap();
        let update =
            Update { key: Some("shelf".to_owned()), two_way_key: Some("keeper".to_owned()), ..Update::default() };
        let error = db.update_relationship("books", "library", update).await.unwrap_err();
        assert_eq!(error.message(), "Failed to update relationship indexes for 'library': Index not found");
        assert_eq!(index(&db, "books", "_index_library").await.unwrap().attributes, ["library"]);
        assert!(index(&db, "books", "_index_shelf").await.is_none());
        assert!(attribute_keys(&db, "books").await.contains(&"library".to_owned()));
        assert!(!attribute_keys(&db, "books").await.contains(&"shelf".to_owned()));
        assert!(attribute_keys(&db, "authors").await.contains(&"owner".to_owned()));
        assert!(!attribute_keys(&db, "authors").await.contains(&"keeper".to_owned()));
    });
}

#[test]
fn an_adapter_that_does_not_create_the_relationship_fails_the_create() {
    block_on(async {
        let (adapter, db) = library().await;
        adapter.on(|call| match call {
            Call::CreateRelationship { .. } => Some(Reply::Bool(false)),
            Call::DeleteCollection { collection } if collection.starts_with('_') => {
                Some(Reply::Error(Error::new(Kind::Runtime, format!("cannot drop {collection}"))))
            }
            _ => None,
        });
        let many = Relationship::many_to_many("authors").two_way(true).key("writers").two_way_key("works");
        let error = db.create_relationship("books", many).await.unwrap_err();
        assert_eq!((error.kind(), error.message()), (Kind::Refused, "Failed to create relationship"));
        assert!(!attribute_keys(&db, "books").await.contains(&"writers".to_owned()));
        assert!(!attribute_keys(&db, "authors").await.contains(&"works".to_owned()));
    });
}

#[test]
fn a_relationship_only_in_the_schema_is_adopted() {
    block_on(async {
        let (adapter, db) = library().await;
        adapter.on(|call| {
            matches!(call, Call::CreateRelationship { .. })
                .then(|| Reply::Error(Error::duplicate("Relationship already exists in the schema")))
        });
        assert_eq!(db.create_relationship("books", many_to_one()).await.unwrap().key.as_deref(), Some("author"));
        assert!(attribute_keys(&db, "books").await.contains(&"author".to_owned()));
        assert!(attribute_keys(&db, "authors").await.contains(&"books".to_owned()));
        adapter.off();

        db.create_document("authors", doc(&[(document::ID, "ada"), ("name", "Ada")])).await.unwrap();
        db.create_document("books", doc(&[(document::ID, "notes"), ("title", "Notes"), ("author", "ada")]))
            .await
            .unwrap();
        let book = db.get_document("books", "notes", Vec::new(), false).await.unwrap();
        let author = book.get("author").and_then(crate::value::as_document).expect("the related author");
        assert_eq!(author.id(), "ada");
    });
}

#[test]
fn a_failed_index_rolls_back_and_a_failed_relationship_cleanup_is_logged() {
    block_on(async {
        let (adapter, db) = library().await;
        adapter.on(|call| match call {
            Call::CreateIndex { index, .. } if index.key == "_index_owner" => {
                Some(Reply::Error(Error::new(Kind::Runtime, "cannot index the owner")))
            }
            Call::DeleteRelationship { .. } => {
                Some(Reply::Error(Error::new(Kind::Runtime, "cannot drop the relationship")))
            }
            _ => None,
        });
        let one_to_one = Relationship::one_to_one("authors").two_way(true).key("library").two_way_key("owner");
        let error = db.create_relationship("books", one_to_one).await.unwrap_err();
        assert_eq!(error.message(), "Failed to create relationship indexes: cannot index the owner");
        assert!(!attribute_keys(&db, "books").await.contains(&"library".to_owned()));
        assert!(!attribute_keys(&db, "authors").await.contains(&"owner".to_owned()));
        assert!(index(&db, "books", "_index_library").await.is_none(), "the index created before is dropped");
    });
}

#[test]
fn an_update_without_changes_is_accepted_and_an_unknown_relationship_is_not_found() {
    block_on(async {
        let (_, db) = library().await;
        db.create_relationship("books", many_to_one()).await.unwrap();
        let before = relationship(&db, "books", "author").await;
        assert_eq!(db.update_relationship("books", "author", Update::default()).await.unwrap(), before);
        assert_eq!(relationship(&db, "books", "author").await, before);
        let error = db.update_relationship("books", "missing", rename("other")).await.unwrap_err();
        assert_eq!((error.kind(), error.message()), (Kind::NotFound, "Relationship not found"));
    });
}

#[test]
fn renaming_from_the_child_side_of_a_one_to_many_renames_its_index() {
    block_on(async {
        let (_, db) = library().await;
        let one_to_many = Relationship::one_to_many("books").two_way(true).key("books").two_way_key("author");
        db.create_relationship("authors", one_to_many).await.unwrap();
        db.create_document("authors", doc(&[(document::ID, "ada"), ("name", "Ada")])).await.unwrap();
        db.create_document("books", doc(&[(document::ID, "notes"), ("title", "Notes"), ("author", "ada")]))
            .await
            .unwrap();
        assert_eq!(
            db.update_relationship("books", "author", rename("writer")).await.unwrap().key.as_deref(),
            Some("writer")
        );
        assert_eq!(index(&db, "books", "_index_writer").await.unwrap().attributes, ["writer"]);
        assert!(index(&db, "books", "_index_author").await.is_none());
        let found = db
            .find("books", vec![crate::query::Query::equal("writer", ["ada"])], crate::permission::PermissionType::Read)
            .await
            .unwrap();
        assert_eq!(found.iter().map(|d| d.id().to_owned()).collect::<Vec<_>>(), ["notes"]);
    });
}

#[test]
fn renaming_the_parent_key_from_the_child_side_of_a_many_to_one_renames_its_index() {
    block_on(async {
        let (_, db) = library().await;
        db.create_relationship("books", many_to_one()).await.unwrap();
        let update = Update { two_way_key: Some("writer".to_owned()), ..Update::default() };
        assert_eq!(
            db.update_relationship("authors", "books", update).await.unwrap().two_way_key.as_deref(),
            Some("writer")
        );
        assert_eq!(index(&db, "books", "_index_writer").await.unwrap().attributes, ["writer"]);
        assert!(index(&db, "books", "_index_author").await.is_none());
        assert_eq!(relationship(&db, "authors", "books").await.two_way_key.as_deref(), Some("writer"));
    });
}

#[test]
fn an_adapter_that_does_not_update_or_fails_the_update_keeps_the_relationship() {
    block_on(async {
        let (adapter, db) = library().await;
        db.create_relationship("books", many_to_one()).await.unwrap();

        adapter.on(|call| matches!(call, Call::UpdateRelationship { .. }).then_some(Reply::Bool(false)));
        let error = db.update_relationship("books", "author", rename("writer")).await.unwrap_err();
        assert_eq!((error.kind(), error.message()), (Kind::Refused, "Failed to update relationship 'author'"));

        adapter.on(|call| {
            matches!(call, Call::UpdateRelationship { .. })
                .then(|| Reply::Error(Error::new(Kind::Runtime, "the engine failed the rename")))
        });
        let error = db.update_relationship("books", "author", rename("writer")).await.unwrap_err();
        assert_eq!(error.message(), "Failed to update relationship 'author': the engine failed the rename");

        for failure in [Error::not_found("Attribute not found"), Error::duplicate("Attribute already exists")] {
            let reply = failure.clone();
            adapter
                .on(move |call| matches!(call, Call::UpdateRelationship { .. }).then(|| Reply::Error(reply.clone())));
            let error = db.update_relationship("books", "author", rename("writer")).await.unwrap_err();
            assert_eq!((error.kind(), error.message()), (failure.kind(), failure.message()));
        }

        let keys = attribute_keys(&db, "books").await;
        assert!(keys.contains(&"author".to_owned()) && !keys.contains(&"writer".to_owned()));
    });
}

#[test]
fn a_relationship_whose_column_is_gone_is_still_deleted() {
    block_on(async {
        let (adapter, db) = library().await;
        db.create_relationship("books", many_to_one()).await.unwrap();
        adapter.on(|call| {
            matches!(call, Call::DeleteRelationship { .. })
                .then(|| Reply::Error(Error::not_found("Relationship not found in the schema")))
        });
        db.delete_relationship("books", "author").await.unwrap();
        assert!(!attribute_keys(&db, "books").await.contains(&"author".to_owned()));
        assert!(!attribute_keys(&db, "authors").await.contains(&"books".to_owned()));
    });
}

#[test]
fn a_drop_the_adapter_does_not_make_keeps_the_relationship_its_indexes_and_its_junction() {
    block_on(async {
        for (refuse, expected) in [(true, Kind::Refused), (false, Kind::Runtime)] {
            let (adapter, db) = library().await;
            db.create_relationship("books", many_to_one()).await.unwrap();
            let many = Relationship::many_to_many("authors").two_way(true).key("writers").two_way_key("works");
            db.create_relationship("books", many).await.unwrap();
            adapter.on(move |call| {
                matches!(call, Call::DeleteRelationship { .. }).then(|| {
                    if refuse {
                        Reply::Bool(false)
                    } else {
                        Reply::Error(Error::new(Kind::Runtime, "the engine failed the drop"))
                    }
                })
            });
            let error = db.delete_relationship("books", "author").await.unwrap_err();
            assert_eq!(error.kind(), expected);
            assert!(attribute_keys(&db, "books").await.contains(&"author".to_owned()));
            assert!(attribute_keys(&db, "authors").await.contains(&"books".to_owned()));
            assert_eq!(index(&db, "books", "_index_author").await.unwrap().attributes, ["author"]);

            let error = db.delete_relationship("books", "writers").await.unwrap_err();
            assert_eq!(error.kind(), expected);
            assert!(attribute_keys(&db, "books").await.contains(&"writers".to_owned()));
            let junction = db
                .get_collection("books")
                .await
                .unwrap()
                .sequence()
                .map(crate::value::to_text)
                .zip(db.get_collection("authors").await.unwrap().sequence().map(crate::value::to_text))
                .map(|(b, a)| format!("_{b}_{a}"))
                .unwrap();
            let mut junction_keys = attribute_keys(&db, &junction).await;
            junction_keys.sort();
            assert_eq!(junction_keys, ["works", "writers"]);
        }
    });
}

#[test]
fn a_failed_definition_write_on_delete_reports_the_indexes_it_cannot_restore() {
    block_on(async {
        let (adapter, db) = library().await;
        db.create_relationship("books", many_to_one()).await.unwrap();
        let armed = Arc::new(AtomicBool::new(true));
        let flag = armed.clone();
        adapter.on(move |call| {
            if !flag.load(Ordering::SeqCst) {
                return None;
            }
            match call {
                Call::UpdateDocument { collection, id, document, .. }
                    if collection.id() == METADATA
                        && id == "books"
                        && !written_keys(document).contains(&"author".to_owned()) =>
                {
                    Some(Reply::Error(runtime("the definitions could not be written")))
                }
                Call::CreateIndex { .. } => Some(Reply::Error(runtime("the index could not be restored"))),
                _ => None,
            }
        });
        let error = db.delete_relationship("books", "author").await.unwrap_err();
        let metadata = "Failed to persist metadata after retries for relationship deletion 'author': the definitions could not be written";
        assert_eq!(
            error.message(),
            format!(
                "Failed to restore the indexes of 'books' (rollback incomplete): the index could not be restored | Cause: {metadata}"
            )
        );
        assert!(error.is_a(Kind::Database));
        let previous = error.previous().expect("the metadata failure is the cause");
        assert!(previous.is_a(Kind::Database));
        assert_eq!(previous.message(), metadata);
        let failure = previous.previous().expect("the failed write is the metadata failure's cause");
        assert_eq!((failure.kind(), failure.message()), (Kind::Runtime, "the definitions could not be written"));
        armed.store(false, Ordering::SeqCst);
        assert!(attribute_keys(&db, "books").await.contains(&"author".to_owned()));
    });
}

#[test]
fn deleting_a_relationship_drops_its_index_storage_and_both_definitions() {
    block_on(async {
        let (adapter, db) = library().await;
        db.create_relationship("books", many_to_one()).await.unwrap();
        db.delete_relationship("books", "author").await.unwrap();
        assert_eq!(attribute_keys(&db, "books").await, ["title"]);
        assert_eq!(attribute_keys(&db, "authors").await, ["name"]);
        assert!(index_keys(&db, "books").await.is_empty());
        assert_eq!(adapter.count("deleteRelationship"), 1);
    });
}

type UpdateCall = (Option<String>, Option<String>, Option<String>, Option<String>, Option<bool>);

#[test]
fn a_failed_index_rename_after_a_one_way_flip_undoes_exactly_the_schema_rename() {
    block_on(async {
        let (adapter, database) = library().await;
        let calls: Arc<Mutex<Vec<UpdateCall>>> = Arc::default();
        let recorded = calls.clone();
        adapter.on(move |call| {
            if let Call::UpdateRelationship { relationship, update, .. } = call {
                recorded.lock().unwrap().push((
                    relationship.key.clone(),
                    relationship.two_way_key.clone(),
                    update.key.clone(),
                    update.two_way_key.clone(),
                    update.two_way,
                ));
            }
            None
        });
        database.create_relationship("books", one_to_one_library()).await.unwrap();
        database.delete_index("books", "_index_library").await.unwrap();

        let update = Update {
            key: Some("shelf".to_owned()),
            two_way_key: Some("keeper".to_owned()),
            two_way: Some(false),
            ..Update::default()
        };
        let error = database.update_relationship("books", "library", update).await.unwrap_err();
        assert!(error.is_a(Kind::Database));
        assert_eq!(error.message(), "Failed to update relationship indexes for 'library': Index not found");

        let call = |key: &str, two_way_key: &str, new_key: &str, new_two_way_key: &str| {
            (
                Some(key.to_owned()),
                Some(two_way_key.to_owned()),
                Some(new_key.to_owned()),
                Some(new_two_way_key.to_owned()),
                Some(false),
            )
        };
        assert_eq!(
            *calls.lock().unwrap(),
            [call("library", "owner", "shelf", "keeper"), call("shelf", "keeper", "library", "owner")],
            "the undo reverses the forward rename with the same direction, so it moves no field the forward call left"
        );
        assert!(relationship(&database, "books", "library").await.two_way);
    });
}

#[test]
fn a_schema_rename_the_adapter_refuses_to_reverse_is_an_incomplete_rollback() {
    block_on(async {
        let (adapter, database) = library().await;
        let calls = Arc::new(AtomicUsize::new(0));
        let counted = calls.clone();
        adapter.on(move |call| {
            (matches!(call, Call::UpdateRelationship { .. }) && counted.fetch_add(1, Ordering::SeqCst) + 1 > 1)
                .then_some(Reply::Bool(false))
        });
        database.create_relationship("books", one_to_one_library()).await.unwrap();
        database.delete_index("books", "_index_library").await.unwrap();

        let error = database.update_relationship("books", "library", rename("shelf")).await.unwrap_err();
        assert!(error.is_a(Kind::Database));
        assert_eq!(
            error.message(),
            "Failed to restore relationship 'library' (rollback incomplete): Failed to rename relationship 'shelf' back to 'library' | Cause: Index not found"
        );
        assert!(error.previous().is_some_and(|previous| previous.is_a(Kind::NotFound)));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    });
}

#[test]
fn an_index_restore_that_fails_after_a_refused_undo_is_reported_with_it() {
    block_on(async {
        let (adapter, database) = library().await;
        let calls = Arc::new(AtomicUsize::new(0));
        let armed = Arc::new(AtomicBool::new(false));
        let (counted, flag) = (calls.clone(), armed.clone());
        adapter.on(move |call| match call {
            Call::UpdateRelationship { .. } => {
                (counted.fetch_add(1, Ordering::SeqCst) + 1 > 1).then_some(Reply::Bool(false))
            }
            Call::CreateIndex { index, .. } if flag.load(Ordering::SeqCst) && index.key == "name_owner" => {
                Some(Reply::Error(runtime("the unique index could not be rebuilt")))
            }
            _ => None,
        });
        database.create_relationship("books", one_to_one_library()).await.unwrap();
        database
            .create_index("authors", Index::unique("name_owner", ["name", "owner"], Vec::new(), Vec::new()).unwrap())
            .await
            .unwrap();
        database.delete_index("books", "_index_library").await.unwrap();
        armed.store(true, Ordering::SeqCst);

        let update = Update { key: Some("shelf".to_owned()), two_way: Some(false), ..Update::default() };
        let error = database.update_relationship("books", "library", update).await.unwrap_err();
        assert!(error.is_a(Kind::Database));
        assert_eq!(
            error.message(),
            "Failed to restore relationship 'library' (rollback incomplete): Failed to rename relationship 'shelf' back to 'library' | Failed to restore the indexes of 'authors' (rollback incomplete): the unique index could not be rebuilt | Cause: Index not found"
        );
        let previous = error.previous().expect("the index failure is the cause");
        assert_eq!((previous.kind(), previous.message()), (Kind::NotFound, "Index not found"));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    });
}

#[test]
fn a_unique_index_over_a_relationship_refuses_a_duplicate() {
    block_on(async {
        for engine in ENGINES {
            for (row, attributes) in [
                ("over two relationships", ["author", "editor"]),
                ("over a relationship and a string", ["author", "title"]),
            ] {
                let case = &format!("{engine:?} {row}");
                let database = database(engine).await;
                database
                    .create_relationship("books", Relationship::many_to_one("authors").key("author"))
                    .await
                    .expect(case);
                database
                    .create_relationship(
                        "books",
                        Relationship::many_to_one("authors").key("editor").two_way_key("edited"),
                    )
                    .await
                    .expect(case);
                database
                    .create_index("books", Index::unique("pair", attributes, Vec::new(), Vec::new()).unwrap())
                    .await
                    .expect(case);
                seed_authors(&database).await;

                for [id, title, author, editor] in [
                    ["notes", "Notes", "ada", "grace"],
                    ["letters", "Letters", "ada", "ada"],
                    ["essays", "Notes", "grace", "grace"],
                ] {
                    let book = doc(&[(document::ID, id), ("title", title), ("author", author), ("editor", editor)]);
                    database.create_document("books", book).await.expect(case);
                }

                let copy = doc(&[(document::ID, "copy"), ("title", "Notes"), ("author", "ada"), ("editor", "grace")]);
                assert_duplicate_refused(case, database.create_document("books", copy).await);
            }
        }
    });
}

/// The index or collection a case of
/// [`an_index_on_a_relationship_without_a_column_is_refused`] creates.
async fn create_unindexable(database: &Database, case: usize) -> Result<()> {
    match case {
        0 => database
            .create_index("authors", Index::key("by_books", ["books"], Vec::new(), Vec::new())?)
            .await
            .map(|_| ()),
        1 => database
            .create_index("authors", Index::unique("name_books", ["name", "books"], Vec::new(), Vec::new())?)
            .await
            .map(|_| ()),
        2 => database
            .create_index("books", Index::key("by_editors", ["editors"], Vec::new(), Vec::new())?)
            .await
            .map(|_| ()),
        3 => database
            .create_index("authors", Index::unique("edited_name", ["edited", "name"], Vec::new(), Vec::new())?)
            .await
            .map(|_| ()),
        _ => {
            let writers = Attribute::relationship(
                "writers",
                Relationship::many_to_many("authors").two_way_key("shelves"),
                RelationshipSide::Parent,
            )?;
            let shelves = collection(
                "shelves",
                vec![Attribute::string("label", 64), writers],
                vec![Index::key("by_writers", ["label", "writers"], Vec::new(), Vec::new())?],
            );
            database.create_collection(shelves).await.map(|_| ())
        }
    }
}

#[test]
fn an_index_on_a_relationship_without_a_column_is_refused() {
    block_on(async {
        let related =
            |key: &str| format!("Cannot index relationship \"{key}\": its value is stored on the related collection.");
        let junction =
            |key: &str| format!("Cannot index relationship \"{key}\": its value is stored in a junction collection.");
        let rows = [
            ("the child of a one-way relationship", related("books")),
            ("a unique over the child of a one-way relationship", related("books")),
            ("the parent of a many-to-many", junction("editors")),
            ("a unique over the child of a many-to-many", junction("edited")),
            ("a new collection", junction("writers")),
        ];
        for engine in ENGINES {
            for (position, (row, message)) in rows.iter().enumerate() {
                let case = &format!("{engine:?} {row}");
                let database = database(engine).await;
                database
                    .create_relationship(
                        "books",
                        Relationship::many_to_one("authors").key("author").two_way_key("books"),
                    )
                    .await
                    .expect(case);
                database
                    .create_relationship(
                        "books",
                        Relationship::many_to_many("authors").two_way(true).key("editors").two_way_key("edited"),
                    )
                    .await
                    .expect(case);
                let books = index_keys(&database, "books").await;
                let authors = index_keys(&database, "authors").await;

                let error = create_unindexable(&database, position)
                    .await
                    .err()
                    .unwrap_or_else(|| panic!("{case}: the index must be refused with: {message}"));
                assert!(error.is_a(Kind::Index), "{case}: {:?}: {}", error.kind(), error.message());
                assert_eq!(error.message(), message, "{case}");

                assert_eq!(index_keys(&database, "books").await, books, "{case}");
                assert_eq!(index_keys(&database, "authors").await, authors, "{case}");
                assert!(
                    database.silent(database.find_collection("shelves")).await.expect(case).is_none(),
                    "{case}: a refused collection is not created"
                );
            }
        }
    });
}

#[test]
fn deleting_a_relationship_shrinks_the_indexes_of_both_sides_and_drops_the_unique_ones() {
    block_on(async {
        let rows = [
            ("from the parent", "books", "title", "books", "author"),
            ("from the child", "books", "title", "authors", "book"),
            ("self-referencing", "authors", "name", "authors", "author"),
        ];
        for engine in ENGINES {
            for (row, parent, other, collection, key) in rows {
                let case = &format!("{engine:?} {row}");
                let database = database(engine).await;
                database.create_relationship(parent, one_to_one_author()).await.expect(case);
                let indexes = [
                    (parent, Index::key("by_author", ["author"], Vec::new(), vec![desc()])),
                    (parent, Index::key("other_author", [other, "author"], vec![Some(32), None], vec![desc(), asc()])),
                    (parent, Index::unique("author_other", ["author", other], Vec::new(), Vec::new())),
                    ("authors", Index::key("name_book", ["name", "book"], Vec::new(), vec![asc(), desc()])),
                    ("authors", Index::unique("book_name", ["book", "name"], Vec::new(), Vec::new())),
                ];
                for (target, index) in indexes {
                    database.create_index(target, index.unwrap()).await.expect(case);
                }

                database.delete_relationship(collection, key).await.expect(case);

                assert!(!attribute_keys(&database, parent).await.contains(&"author".to_owned()), "{case}");
                assert!(!attribute_keys(&database, "authors").await.contains(&"book".to_owned()), "{case}");
                let remaining: &[(&str, &[&str])] = if parent == "authors" {
                    &[("authors", &["other_author", "name_book"])]
                } else {
                    &[("books", &["other_author"]), ("authors", &["name_book"])]
                };
                for (target, keys) in remaining {
                    assert_eq!(
                        index_keys(&database, target).await,
                        *keys,
                        "{case}: the relationship, emptied and unique indexes are dropped and the rest shrunk in place"
                    );
                }
                let shrunk = index(&database, parent, "other_author").await.expect(case);
                assert_eq!(shrunk.attributes, [other], "{case}");
                assert_eq!(shrunk.lengths, [Some(32)], "{case}");
                assert_eq!(shrunk.orders, [desc()], "{case}");
                assert_eq!(index_attributes(&database, "authors", "name_book").await, ["name"], "{case}");
                if engine == Engine::Sqlite {
                    assert_eq!(
                        schema_columns(&database, parent, "other_author").await,
                        Some(vec![other.to_owned()]),
                        "{case}"
                    );
                    assert_eq!(
                        schema_columns(&database, "authors", "name_book").await,
                        Some(vec!["name".to_owned()]),
                        "{case}"
                    );
                    assert_eq!(schema_columns(&database, parent, "author_other").await, None, "{case}");
                    assert_eq!(schema_columns(&database, "authors", "book_name").await, None, "{case}");
                }

                let mut targets = vec![(parent, other)];
                if parent != "authors" {
                    targets.push(("authors", "name"));
                }
                for (target, attribute) in targets {
                    for id in ["first", "second"] {
                        database
                            .create_document(target, doc(&[(document::ID, id), (attribute, "Same")]))
                            .await
                            .expect(case);
                    }
                    assert_eq!(
                        database.count(target, Vec::new(), None).await.expect(case),
                        2,
                        "{case}: no unique index is left on {target}.{attribute}"
                    );
                }
            }
        }
    });
}

#[test]
fn a_pruned_index_identical_to_a_relationship_index_is_deleted() {
    block_on(async {
        let many_to_one = Relationship::many_to_one("authors").key("author");
        let rows = [
            ("without orders", many_to_one.clone(), Vec::new(), true),
            ("in ascending order", many_to_one.clone(), vec![asc(), asc()], true),
            ("in descending order", many_to_one, vec![desc(), asc()], false),
            (
                "beside a unique relationship index",
                Relationship::one_to_one("authors").key("author"),
                Vec::new(),
                false,
            ),
        ];
        for engine in ENGINES {
            for (row, relationship, orders, identical) in rows.clone() {
                let case = &format!("{engine:?} {row}");
                let database = database(engine).await;
                database.create_relationship("books", relationship).await.expect(case);
                database
                    .create_relationship(
                        "books",
                        Relationship::many_to_one("authors").key("editor").two_way_key("edited"),
                    )
                    .await
                    .expect(case);
                database
                    .create_index(
                        "books",
                        Index::key("author_editor", ["author", "editor"], Vec::new(), orders.clone()).unwrap(),
                    )
                    .await
                    .expect(case);
                let kept = index(&database, "books", "_index_author").await;

                database.delete_relationship("books", "editor").await.expect(case);

                let expected: &[&str] =
                    if identical { &["_index_author"] } else { &["_index_author", "author_editor"] };
                assert_eq!(index_keys(&database, "books").await, expected, "{case}");
                assert_eq!(
                    index(&database, "books", "_index_author").await,
                    kept,
                    "{case}: the relationship index is kept as it was"
                );
                let pruned = index(&database, "books", "author_editor").await;
                assert_eq!(
                    pruned.as_ref().map(|index| index.attributes.clone()),
                    (!identical).then(|| vec!["author".to_owned()]),
                    "{case}"
                );
                assert_eq!(
                    pruned.map(|index| index.orders),
                    (!identical).then(|| orders.iter().take(1).copied().collect()),
                    "{case}"
                );
                if engine == Engine::Sqlite {
                    assert_eq!(
                        schema_columns(&database, "books", "author_editor").await,
                        (!identical).then(|| vec!["author".to_owned()]),
                        "{case}"
                    );
                    assert_eq!(
                        schema_columns(&database, "books", "_index_author").await,
                        Some(vec!["author".to_owned()]),
                        "{case}"
                    );
                }
            }
        }
    });
}

#[test]
fn renaming_a_relationship_renames_it_in_the_user_indexes() {
    block_on(async {
        let many_to_one = Relationship::many_to_one("authors").two_way(true).key("author").two_way_key("books");
        let one_to_many = Relationship::one_to_many("books").two_way(true).key("books").two_way_key("author");
        let two_way_key = Update { two_way_key: Some("writer".to_owned()), ..Update::default() };
        let rows = [
            ("the key from the parent", "books", many_to_one.clone(), "books", "author", rename("writer")),
            ("the two-way key from the child", "books", many_to_one, "authors", "books", two_way_key.clone()),
            ("the two-way key from the parent", "authors", one_to_many.clone(), "authors", "books", two_way_key),
            ("the key from the child", "authors", one_to_many, "books", "author", rename("writer")),
        ];
        for engine in ENGINES {
            for (row, owner, relationship, collection, key, update) in rows.clone() {
                let case = &format!("{engine:?} {row}");
                let database = database(engine).await;
                database.create_relationship(owner, relationship).await.expect(case);
                database
                    .create_index(
                        "books",
                        Index::unique("author_title", ["author", "title"], Vec::new(), Vec::new()).unwrap(),
                    )
                    .await
                    .expect(case);
                seed_authors(&database).await;

                database.update_relationship(collection, key, update).await.expect(case);

                assert_eq!(index_attributes(&database, "books", "author_title").await, ["writer", "title"], "{case}");
                if engine == Engine::Sqlite {
                    assert_eq!(
                        schema_columns(&database, "books", "author_title").await,
                        Some(vec!["writer".to_owned(), "title".to_owned()]),
                        "{case}"
                    );
                }
                database
                    .create_document("books", doc(&[(document::ID, "notes"), ("title", "Notes"), ("writer", "ada")]))
                    .await
                    .expect(case);
                let copy = doc(&[(document::ID, "copy"), ("title", "Notes"), ("writer", "ada")]);
                assert_duplicate_refused(case, database.create_document("books", copy).await);
            }
        }
    });
}

/// A case of [`a_self_relationship_is_created_renamed_and_deleted_with_its_indexes`]:
/// its name, the relationship, its key and two-way key each with its new
/// key, and the keys that hold a value.
type SelfRelationship = (&'static str, Relationship, [(&'static str, &'static str); 2], &'static [&'static str]);

#[test]
fn a_self_relationship_is_created_renamed_and_deleted_with_its_indexes() {
    block_on(async {
        let rows: [SelfRelationship; 3] = [
            (
                "one to one",
                Relationship::one_to_one("nodes").two_way(true).key("next").two_way_key("previous"),
                [("next", "successor"), ("previous", "predecessor")],
                &["next", "previous"],
            ),
            (
                "one to many",
                Relationship::one_to_many("nodes").two_way(true).key("children").two_way_key("parent"),
                [("children", "offspring"), ("parent", "ancestor")],
                &["parent"],
            ),
            (
                "many to one",
                Relationship::many_to_one("nodes").two_way(true).key("parent").two_way_key("children"),
                [("parent", "ancestor"), ("children", "offspring")],
                &["parent"],
            ),
        ];
        let others = ["name", "rank"];
        let link = Update { key: Some("link".to_owned()), two_way_key: Some("link".to_owned()), ..Update::default() };
        for engine in ENGINES {
            for (row, relationship, renames, valued) in rows.clone() {
                let case = &format!("{engine:?} {row}");
                let renamed = |key: &str| renames.iter().find(|(from, _)| *from == key).map(|(_, to)| *to).unwrap();
                let [(key, new_key), (two_way_key, new_two_way_key)] = renames;
                let database = database(engine).await;
                database
                    .create_collection(collection(
                        "nodes",
                        vec![Attribute::string("name", 64), Attribute::integer("rank")],
                        Vec::new(),
                    ))
                    .await
                    .expect(case);

                assert_duplicate_refused(case, database.create_relationship("nodes", relationship.apply(&link)).await);
                assert_duplicate_refused(
                    case,
                    database.create_relationship("nodes", Relationship::many_to_one("nodes")).await,
                );
                database.create_relationship("nodes", relationship.clone()).await.expect(case);
                assert_duplicate_refused(case, database.update_relationship("nodes", key, link.clone()).await);
                assert_eq!(
                    attribute_keys(&database, "nodes").await,
                    ["name", "rank", key, two_way_key],
                    "{case}: a refused relationship changes no attribute"
                );
                for (position, valued_key) in valued.iter().enumerate() {
                    assert_eq!(
                        index_attributes(&database, "nodes", &format!("_index_{valued_key}")).await,
                        [*valued_key],
                        "{case}"
                    );
                    let by =
                        Index::key(format!("by_{valued_key}"), [*valued_key, others[position]], Vec::new(), Vec::new());
                    database.create_index("nodes", by.unwrap()).await.expect(case);
                }

                let update = Update {
                    key: Some(new_key.to_owned()),
                    two_way_key: Some(new_two_way_key.to_owned()),
                    ..Update::default()
                };
                database.update_relationship("nodes", key, update).await.expect(case);

                assert_eq!(
                    attribute_keys(&database, "nodes").await,
                    ["name", "rank", new_key, new_two_way_key],
                    "{case}"
                );
                for (position, valued_key) in valued.iter().enumerate() {
                    let renamed = renamed(valued_key);
                    let by = format!("by_{valued_key}");
                    let generated = format!("_index_{renamed}");
                    assert_eq!(index_attributes(&database, "nodes", &by).await, [renamed, others[position]], "{case}");
                    assert_eq!(index_attributes(&database, "nodes", &generated).await, [renamed], "{case}");
                    if engine == Engine::Sqlite {
                        assert_eq!(
                            schema_columns(&database, "nodes", &by).await,
                            Some(vec![renamed.to_owned(), others[position].to_owned()]),
                            "{case}"
                        );
                        assert_eq!(
                            schema_columns(&database, "nodes", &generated).await,
                            Some(vec![renamed.to_owned()]),
                            "{case}"
                        );
                    }
                }

                database.delete_relationship("nodes", new_key).await.expect(case);

                assert_eq!(attribute_keys(&database, "nodes").await, others, "{case}");
                let by: Vec<String> = valued.iter().map(|valued_key| format!("by_{valued_key}")).collect();
                assert_eq!(index_keys(&database, "nodes").await, by, "{case}");
                for (position, by) in by.iter().enumerate() {
                    assert_eq!(index_attributes(&database, "nodes", by).await, [others[position]], "{case}");
                    if engine == Engine::Sqlite {
                        assert_eq!(
                            schema_columns(&database, "nodes", by).await,
                            Some(vec![others[position].to_owned()]),
                            "{case}"
                        );
                    }
                }

                database.create_relationship("nodes", relationship).await.expect(case);
                database.delete_collection("nodes").await.expect(case);
                assert!(database.silent(database.find_collection("nodes")).await.expect(case).is_none(), "{case}");
            }
        }
    });
}

#[test]
fn a_one_way_flip_of_a_one_to_one_shrinks_or_drops_the_child_user_indexes() {
    block_on(async {
        let one_way = Update { two_way: Some(false), ..Update::default() };
        let renaming = |field: &str| {
            let mut update = one_way.clone();
            match field {
                "key" => update.key = Some("work".to_owned()),
                _ => update.two_way_key = Some("work".to_owned()),
            }
            update
        };
        let child: &[(&str, &str)] = &[("_index_book", "book")];
        let self_referencing: &[(&str, &str)] = &[("_index_author", "author"), ("_index_book", "book")];
        let rows = [
            ("from the parent", "books", "books", "author", one_way.clone(), "book", child),
            ("from the child", "books", "authors", "book", one_way.clone(), "book", child),
            (
                "from the parent renaming the child key",
                "books",
                "books",
                "author",
                renaming("two way key"),
                "work",
                child,
            ),
            ("from the child renaming its key", "books", "authors", "book", renaming("key"), "work", child),
            ("of a self-relationship", "authors", "authors", "author", one_way.clone(), "book", self_referencing),
            (
                "of a self-relationship renaming the child key",
                "authors",
                "authors",
                "author",
                renaming("two way key"),
                "work",
                self_referencing,
            ),
        ];
        for engine in ENGINES {
            for (row, parent, collection, key, update, child, generated) in rows.clone() {
                let case = &format!("{engine:?} {row}");
                let generated: BTreeMap<String, Vec<String>> =
                    generated.iter().map(|(index, column)| ((*index).to_owned(), vec![(*column).to_owned()])).collect();
                let database = database(engine).await;
                database.create_relationship(parent, one_to_one_author()).await.expect(case);
                for index in [
                    Index::key("by_name", ["name"], Vec::new(), vec![desc()]),
                    Index::key("book_name", ["book", "name"], vec![None, Some(32)], vec![desc(), asc()]),
                    Index::key("by_book", ["book"], Vec::new(), vec![desc()]),
                    Index::unique("name_book", ["name", "book"], Vec::new(), Vec::new()),
                ] {
                    database.create_index("authors", index.unwrap()).await.expect(case);
                }

                database.update_relationship(collection, key, update).await.expect(case);

                assert!(!relationship(&database, parent, "author").await.two_way, "{case}");
                assert!(!relationship(&database, "authors", child).await.two_way, "{case}");
                let user_indexes: Vec<String> = index_keys(&database, "authors")
                    .await
                    .into_iter()
                    .filter(|index| !index.starts_with(RELATIONSHIP_PREFIX))
                    .collect();
                assert_eq!(
                    user_indexes,
                    ["by_name", "book_name"],
                    "{case}: every user index on the child key is shrunk or dropped in its place"
                );
                let shrunk = index(&database, "authors", "book_name").await.expect(case);
                assert_eq!(shrunk.attributes, ["name"], "{case}");
                assert_eq!(shrunk.lengths, [Some(32)], "{case}");
                assert_eq!(shrunk.orders, [asc()], "{case}");
                assert_eq!(
                    index_attributes(&database, parent, "_index_author").await,
                    ["author"],
                    "{case}: the parent keeps its relationship index"
                );
                assert_eq!(
                    relationship_indexes(&database, "authors").await,
                    generated,
                    "{case}: the child keeps its relationship index on the column the flip leaves under its old key"
                );
                if engine == Engine::Sqlite {
                    assert_eq!(relationship_schema_indexes(&database, "authors").await, generated, "{case}");
                    assert_eq!(
                        schema_columns(&database, "authors", "book_name").await,
                        Some(vec!["name".to_owned()]),
                        "{case}"
                    );
                    assert_eq!(schema_columns(&database, "authors", "by_book").await, None, "{case}");
                    assert_eq!(schema_columns(&database, "authors", "name_book").await, None, "{case}");
                }

                let resized = database
                    .update_attribute("authors", "name", attribute::Update { size: Some(128), ..Default::default() })
                    .await
                    .expect(case);
                assert_eq!(
                    resized.size,
                    Some(128),
                    "{case}: an attribute that shared an index with the child key can be altered"
                );

                let error = database
                    .create_index("authors", Index::key("by_child", [child], Vec::new(), Vec::new()).unwrap())
                    .await
                    .expect_err("the child key of a one-way relationship cannot be indexed");
                assert!(error.is_a(Kind::Index), "{case}: {:?}: {}", error.kind(), error.message());
                assert_eq!(
                    error.message(),
                    format!("Cannot index relationship \"{child}\": its value is stored on the related collection."),
                    "{case}"
                );
            }
        }
    });
}

#[test]
fn a_failed_delete_leaves_every_index_as_it_was() {
    block_on(async {
        for (row, method, skipped) in [
            ("rebuilding a pruned index", "createIndex", 0),
            ("dropping the second pruned index", "deleteIndex", 1),
            ("dropping the relationship", "deleteRelationship", 0),
        ] {
            let (adapter, database) = library().await;
            let failure = format!("the engine failed {method}");
            let armed = Arc::new(AtomicBool::new(false));
            let skipped = Arc::new(AtomicUsize::new(skipped));
            let (flag, message) = (armed.clone(), failure.clone());
            adapter.on(move |call| {
                if call.method() != method || !flag.load(Ordering::SeqCst) {
                    return None;
                }
                if skipped.fetch_sub(1, Ordering::SeqCst) != 0 {
                    return None;
                }
                flag.store(false, Ordering::SeqCst);
                Some(Reply::Error(runtime(&message)))
            });
            database.create_relationship("books", many_to_one()).await.expect(row);
            for index in [
                Index::key("by_author", ["author"], Vec::new(), vec![desc()]),
                Index::unique("title_author", ["title", "author"], Vec::new(), Vec::new()),
                Index::key("author_title", ["author", "title"], vec![None, Some(32)], vec![asc(), desc()]),
            ] {
                database.create_index("books", index.unwrap()).await.expect(row);
            }
            seed_authors(&database).await;
            for (id, author) in [("notes", "ada"), ("letters", "grace")] {
                database
                    .create_document("books", doc(&[(document::ID, id), ("title", "Notes"), ("author", author)]))
                    .await
                    .expect(row);
            }
            let indexes = index_definitions(&database, "books").await;
            armed.store(true, Ordering::SeqCst);

            let error =
                database.delete_relationship("books", "author").await.expect_err("a delete the engine fails must fail");
            assert!(error.message().contains(&failure), "{row}: {}", error.message());

            assert!(!armed.load(Ordering::SeqCst), "{row}: the failure was injected");
            assert!(attribute_keys(&database, "books").await.contains(&"author".to_owned()), "{row}");
            assert!(attribute_keys(&database, "authors").await.contains(&"books".to_owned()), "{row}");
            assert_eq!(
                index_definitions(&database, "books").await,
                indexes,
                "{row}: every index is back as it was, in its place"
            );
            let copy = doc(&[(document::ID, "copy"), ("title", "Notes"), ("author", "ada")]);
            assert_duplicate_refused(row, database.create_document("books", copy).await);
        }
    });
}

/// Records each `updateRelationship()` as `<key>-><new key>`, and fails
/// every one after the first, the undo, with `the schema rename could not
/// be reversed`.
fn failing_undo(renames: &Arc<Mutex<Vec<String>>>, call: &Call) -> Option<Reply> {
    let Call::UpdateRelationship { relationship, update, .. } = call else { return None };
    let mut renames = renames.lock().unwrap();
    renames.push(format!(
        "{}->{}",
        relationship.key.as_deref().unwrap_or_default(),
        update.key.as_deref().unwrap_or_default()
    ));
    (renames.len() > 1).then(|| Reply::Error(runtime("the schema rename could not be reversed")))
}

/// PHP fails the third to fifth `purgeCachedCollection()` of the junction,
/// the retries of the purge after its two definition writes. The second
/// definition write and the purge that follows it each begin and finish a
/// mutation of the junction's document cache epoch, loading its state once
/// for each, so here every later load of that state fails until the next
/// definition write, the first restore.
#[test]
fn a_failed_junction_purge_whose_schema_rename_cannot_be_reversed_is_an_incomplete_rollback() {
    block_on(async {
        let adapter = Intercepted::new();
        let (cache, caches) = ObservedCache::new();
        let database = Database::new(adapter.clone(), caches);
        database.authorization().add_role("any");
        database
            .set_database("utopiaTests")
            .set_namespace(&crate::database::cache_fixtures::unique("relationship_schema_"));
        database.create(None).await.unwrap();
        prepare(&database).await;
        database.create_relationship("books", many_to_many_writers()).await.unwrap();
        let junction = junction(&database).await;
        let state = format!("{}#state", database.cache_base_keys(&junction, None).await.unwrap().0);

        let renames: Arc<Mutex<Vec<String>>> = Arc::default();
        let definitions = Definitions::of(&database, &["books", "authors", &junction]).await;
        let junction_writes = Arc::new(AtomicUsize::new(0));
        let purging = Arc::new(AtomicBool::new(false));
        let loads = Arc::new(AtomicUsize::new(0));
        let failure = "the junction cache could not be purged";
        {
            let (purging, loads, state) = (purging.clone(), loads.clone(), state.clone());
            cache.intercept(move |operation, key| {
                if !purging.load(Ordering::SeqCst) || !key.eq_ignore_ascii_case(&state) || operation != "loadVersioned"
                {
                    return Ok(());
                }
                match loads.fetch_add(1, Ordering::SeqCst) {
                    0..=3 => Ok(()),
                    _ => Err(failure.to_owned()),
                }
            });
        }
        {
            let (renames, junction) = (renames.clone(), junction.clone());
            adapter.on(move |call| {
                if let Some(reply) = failing_undo(&renames, call) {
                    return Some(reply);
                }
                let Call::UpdateDocument { collection, id, document, .. } = call else { return None };
                if collection.id() != METADATA {
                    return None;
                }
                purging.store(false, Ordering::SeqCst);
                if *id == junction && junction_writes.fetch_add(1, Ordering::SeqCst) + 1 == 2 {
                    purging.store(true, Ordering::SeqCst);
                }
                if id == "books" && definitions.replaced(id, document).as_deref() == Some("authors_of") {
                    return Some(Reply::Error(runtime("the definition could not be restored")));
                }
                definitions.write(id, document);
                None
            });
        }

        let update =
            Update { key: Some("authors_of".to_owned()), two_way_key: Some("written".to_owned()), ..Update::default() };
        let error = database
            .update_relationship("books", "writers", update)
            .await
            .expect_err("a failed junction purge must fail the rename");
        assert_eq!(
            error.message(),
            "Failed to restore relationship 'writers' (rollback incomplete): the schema rename could not be reversed | Cause: the junction cache could not be purged"
        );
        assert!(error.is_a(Kind::Database));
        assert!(error.previous().is_some_and(|previous| previous.message() == failure));

        adapter.off();
        assert_eq!(
            *renames.lock().unwrap(),
            ["writers->authors_of", "authors_of->writers"],
            "the schema rename is undone once, and its failure is reported with the purge failure as its cause"
        );
        let mut junction_keys = attribute_keys(&database, &junction).await;
        junction_keys.sort();
        assert_eq!(junction_keys, ["works", "writers"]);
        assert!(attribute_keys(&database, "authors").await.contains(&"works".to_owned()));
        assert!(!attribute_keys(&database, "authors").await.contains(&"written".to_owned()));
        assert!(
            attribute_keys(&database, "books").await.contains(&"authors_of".to_owned()),
            "the one restore that failed leaves its definition; the others still run"
        );
    });
}

#[test]
fn a_failed_junction_index_rename_is_an_incomplete_rollback_when_every_rollback_step_fails() {
    block_on(async {
        let (adapter, database) = library().await;
        database.create_relationship("books", many_to_many_writers()).await.unwrap();
        let junction = junction(&database).await;
        database.delete_index(&junction, "_index_works").await.unwrap();

        let renames: Arc<Mutex<Vec<String>>> = Arc::default();
        let steps: Arc<Mutex<Vec<String>>> = Arc::default();
        let definitions = Definitions::of(&database, &["books", "authors", &junction]).await;
        {
            let (renames, steps) = (renames.clone(), steps.clone());
            adapter.on(move |call| {
                if let Some(reply) = failing_undo(&renames, call) {
                    return Some(reply);
                }
                match call {
                    Call::RenameIndex { old, new, .. } => {
                        steps.lock().unwrap().push(format!("index {old}->{new}"));
                        (new == "_index_writers")
                            .then(|| Reply::Error(runtime("the index rename could not be reversed")))
                    }
                    Call::UpdateDocument { collection, id, document, .. } if collection.id() == METADATA => {
                        let replaced = definitions.replaced(id, document);
                        let Some(replaced) = replaced.filter(|key| key == "authors_of" || key == "written") else {
                            definitions.write(id, document);
                            return None;
                        };
                        let step = format!("{} {replaced}", if id.starts_with('_') { "junction" } else { id });
                        let mut steps = steps.lock().unwrap();
                        if steps.last() != Some(&step) {
                            steps.push(step);
                        }
                        Some(Reply::Error(runtime("the definition could not be restored")))
                    }
                    _ => None,
                }
            });
        }

        let update =
            Update { key: Some("authors_of".to_owned()), two_way_key: Some("written".to_owned()), ..Update::default() };
        let error = database
            .update_relationship("books", "writers", update)
            .await
            .expect_err("a rename whose second junction index is gone must fail");
        assert!(error.is_a(Kind::Database));
        assert_eq!(
            error.message(),
            "Failed to restore relationship 'writers' (rollback incomplete): the schema rename could not be reversed | Cause: Index not found"
        );
        assert!(error.previous().is_some_and(|previous| previous.is_a(Kind::NotFound)));

        assert_eq!(*renames.lock().unwrap(), ["writers->authors_of", "authors_of->writers"]);
        assert_eq!(
            *steps.lock().unwrap(),
            [
                "index _index_writers->_index_authors_of",
                "index _index_authors_of->_index_writers",
                "index _index_writers->_index_authors_of",
                "index _index_authors_of->_index_writers",
                "books authors_of",
                "authors written",
                "junction authors_of",
                "junction written",
            ],
            "after the forward index rename, the index is renamed back once, with the round trip completePriorIndexRename() makes when that fails, then every rollback step runs although each one fails"
        );
    });
}

#[test]
fn a_user_index_with_the_relationship_prefix_follows_a_rename() {
    block_on(async {
        for engine in ENGINES {
            let case = &format!("{engine:?}");
            let database = database(engine).await;
            database.create_relationship("books", many_to_one()).await.expect(case);
            database
                .create_index(
                    "books",
                    Index::key("_index_custom", ["author", "title"], Vec::new(), Vec::new()).unwrap(),
                )
                .await
                .expect(case);

            database.update_relationship("books", "author", rename("writer")).await.expect(case);

            assert_eq!(index_attributes(&database, "books", "_index_custom").await, ["writer", "title"], "{case}");
            assert_eq!(index_attributes(&database, "books", "_index_writer").await, ["writer"], "{case}");

            database.delete_relationship("books", "writer").await.expect(case);
            assert!(!attribute_keys(&database, "books").await.contains(&"writer".to_owned()), "{case}");
        }
    });
}

/// PHP fails the first `getCollection('books')` after an index is dropped;
/// its metadata writes read the definition with `getDocument()` inside a
/// transaction instead. Both reach the engine alike here, so the failure
/// goes to the first read of the definition outside a transaction.
#[test]
fn a_failed_reread_on_delete_restores_the_shrunk_indexes() {
    block_on(async {
        let (adapter, database) = library().await;
        let failure = "the definition could not be reread";
        let armed = Arc::new(AtomicBool::new(false));
        let rereading = Arc::new(AtomicBool::new(false));
        let transactions = Arc::new(AtomicUsize::new(0));
        {
            let (armed, rereading) = (armed.clone(), rereading.clone());
            adapter.on(move |call| match call {
                Call::StartTransaction => {
                    transactions.fetch_add(1, Ordering::SeqCst);
                    None
                }
                Call::CommitTransaction | Call::RollbackTransaction => {
                    transactions.fetch_sub(1, Ordering::SeqCst);
                    None
                }
                Call::DeleteIndex { .. } => {
                    if armed.swap(false, Ordering::SeqCst) {
                        rereading.store(true, Ordering::SeqCst);
                    }
                    None
                }
                Call::GetDocument { collection, id, .. }
                    if collection.id() == METADATA && id == "books" && transactions.load(Ordering::SeqCst) == 0 =>
                {
                    rereading.swap(false, Ordering::SeqCst).then(|| Reply::Error(runtime(failure)))
                }
                _ => None,
            });
        }
        database.create_relationship("books", many_to_one()).await.unwrap();
        database
            .create_index("books", Index::unique("title_author", ["title", "author"], Vec::new(), Vec::new()).unwrap())
            .await
            .unwrap();
        seed_authors(&database).await;
        for (id, author) in [("notes", "ada"), ("letters", "grace")] {
            database
                .create_document("books", doc(&[(document::ID, id), ("title", "Notes"), ("author", author)]))
                .await
                .unwrap();
        }
        let indexes = index_definitions(&database, "books").await;
        armed.store(true, Ordering::SeqCst);

        let error =
            database.delete_relationship("books", "author").await.expect_err("a delete whose reread fails must fail");
        assert_eq!((error.kind(), error.message()), (Kind::Runtime, failure));

        assert!(!armed.load(Ordering::SeqCst), "an index was dropped before the reread");
        assert!(!rereading.load(Ordering::SeqCst), "the reread failed");
        assert!(attribute_keys(&database, "books").await.contains(&"author".to_owned()));
        assert!(attribute_keys(&database, "authors").await.contains(&"books".to_owned()));
        assert_eq!(index_definitions(&database, "books").await, indexes);
        let copy = doc(&[(document::ID, "copy"), ("title", "Notes"), ("author", "ada")]);
        assert_duplicate_refused("the unique index is back", database.create_document("books", copy).await);
    });
}

#[test]
fn flipping_a_self_relationship_one_way_while_renaming_it_rebuilds_its_index_under_the_new_key() {
    block_on(async {
        for engine in ENGINES {
            let case = &format!("{engine:?}");
            let database = database(engine).await;
            let sequel = Relationship::one_to_one("books").key("sequel").two_way(true).two_way_key("prequel");
            database.create_relationship("books", sequel).await.expect(case);
            database
                .create_index("books", Index::key("series", ["sequel", "prequel"], Vec::new(), Vec::new()).unwrap())
                .await
                .expect(case);

            let update = Update { key: Some("next".to_owned()), two_way: Some(false), ..Update::default() };
            database.update_relationship("books", "sequel", update).await.expect(case);

            assert_eq!(index_attributes(&database, "books", "series").await, ["next"], "{case}");
            assert_eq!(index_attributes(&database, "books", "_index_next").await, ["next"], "{case}");
            assert_eq!(index_attributes(&database, "books", "_index_prequel").await, ["prequel"], "{case}");
            if engine == Engine::Sqlite {
                assert_eq!(schema_columns(&database, "books", "series").await, Some(vec!["next".to_owned()]), "{case}");
            }
        }
    });
}

/// PHP runs this on Memory and on SQLite (`refusingUpdates()`); only
/// Memory's relationship calls can be answered here.
#[test]
fn a_one_way_flip_the_adapter_refuses_to_rename_keeps_the_child_indexes() {
    block_on(async {
        let (adapter, database) = library().await;
        adapter.on(|call| matches!(call, Call::UpdateRelationship { .. }).then_some(Reply::Bool(false)));
        database.create_relationship("books", one_to_one_author()).await.unwrap();
        database
            .create_index("authors", Index::key("name_book", ["name", "book"], Vec::new(), Vec::new()).unwrap())
            .await
            .unwrap();
        let indexes = index_definitions(&database, "authors").await;
        let schema_indexes = schema_index_ids(&database, "authors").await;

        let update = Update { key: Some("writer".to_owned()), two_way: Some(false), ..Update::default() };
        let error = database
            .update_relationship("books", "author", update)
            .await
            .expect_err("a rename the adapter refuses must fail the flip");
        assert_eq!((error.kind(), error.message()), (Kind::Refused, "Failed to update relationship 'author'"));

        assert!(relationship(&database, "authors", "book").await.two_way);
        assert_eq!(index_definitions(&database, "authors").await, indexes);
        assert_eq!(schema_index_ids(&database, "authors").await, schema_indexes);
    });
}

/// PHP runs this on SQLite, whose schema can be read back; here Memory
/// reports schema introspection so the update reads it.
#[test]
fn a_one_way_flip_whose_failed_rename_cannot_be_inspected_restores_the_child_indexes() {
    block_on(async {
        let (adapter, database) = library().await;
        let unreadable = Arc::new(AtomicBool::new(false));
        let cause = "the engine failed the rename";
        {
            let unreadable = unreadable.clone();
            adapter.on(move |call| match call {
                Call::UpdateRelationship { .. } => {
                    unreadable.store(true, Ordering::SeqCst);
                    Some(Reply::Error(runtime(cause)))
                }
                Call::SchemaAttributes { .. } => unreadable
                    .swap(false, Ordering::SeqCst)
                    .then(|| Reply::Error(runtime("the schema could not be read"))),
                _ => None,
            });
        }
        database.create_relationship("books", one_to_one_author()).await.unwrap();
        database
            .create_index(
                "authors",
                Index::unique("unique_name_book", ["name", "book"], Vec::new(), Vec::new()).unwrap(),
            )
            .await
            .unwrap();
        adapter.support(Capability::SchemaIntrospection);
        let indexes = index_definitions(&database, "authors").await;
        let schema_indexes = schema_index_ids(&database, "authors").await;

        let update = Update { key: Some("writer".to_owned()), two_way: Some(false), ..Update::default() };
        let error = database
            .update_relationship("books", "author", update)
            .await
            .expect_err("a rename the adapter fails must fail the flip");
        assert!(error.is_a(Kind::Database) && !error.is_a(Kind::Refused), "{:?}", error.kind());
        assert_eq!(error.message(), "Failed to update relationship 'author': the engine failed the rename");
        assert!(error.previous().is_some_and(|previous| previous.message() == cause));

        assert!(relationship(&database, "authors", "book").await.two_way);
        assert_eq!(index_definitions(&database, "authors").await, indexes);
        assert_eq!(schema_index_ids(&database, "authors").await, schema_indexes);
    });
}

#[test]
fn a_two_way_key_flipped_one_way_and_back_can_be_renamed() {
    block_on(async {
        for engine in ENGINES {
            let case = &format!("{engine:?}");
            let database = database(engine).await;
            database.create_relationship("books", one_to_one_author()).await.expect(case);
            for two_way in [false, true] {
                database
                    .update_relationship("books", "author", Update { two_way: Some(two_way), ..Update::default() })
                    .await
                    .expect(case);
            }

            database
                .update_relationship(
                    "books",
                    "author",
                    Update { two_way_key: Some("x".to_owned()), ..Update::default() },
                )
                .await
                .expect(case);

            assert_eq!(relationship(&database, "books", "author").await.two_way_key.as_deref(), Some("x"), "{case}");
            assert_eq!(index_attributes(&database, "authors", "_index_x").await, ["x"], "{case}");
            assert!(index(&database, "authors", "_index_book").await.is_none(), "{case}");
        }
    });
}

#[test]
fn deleting_a_collection_removes_its_relationships_and_shrinks_the_related_indexes() {
    block_on(async {
        let cascading = |kind: RelationshipType, two_way: bool, key: &str, two_way_key: &str| {
            Relationship::new("authors", kind).key(key).two_way(two_way).two_way_key(two_way_key)
        };
        let mut rows: Vec<(String, Vec<Relationship>, RelationshipSide)> = Vec::new();
        for deleted in RelationshipSide::CASES.iter().copied() {
            for kind in RelationshipType::CASES.iter().copied() {
                for two_way in [true, false] {
                    let direction = if two_way { "two way" } else { "one way" };
                    let row = format!("{} {direction} deleting the {}", kind.as_str(), deleted.as_str());
                    rows.push((row, vec![cascading(kind, two_way, "author", "works")], deleted));
                }
            }
            rows.push((
                format!("two relationships into one collection deleting the {}", deleted.as_str()),
                vec![
                    cascading(RelationshipType::ManyToOne, true, "writer", "written"),
                    cascading(RelationshipType::ManyToOne, true, "editor", "edited"),
                ],
                deleted,
            ));
        }
        for engine in ENGINES {
            for (row, relationships, deleted) in rows.clone() {
                let case = &format!("{engine:?} {row}");
                let database = database(engine).await;
                database.create_attribute("books", Attribute::integer("pages")).await.expect(case);
                database.create_attribute("authors", Attribute::integer("born")).await.expect(case);
                for relationship in &relationships {
                    database.create_relationship("books", relationship.clone()).await.expect(case);
                }
                let (deleted_collection, survivor, side, first, second) = match deleted {
                    RelationshipSide::Parent => ("books", "authors", RelationshipSide::Child, "name", "born"),
                    RelationshipSide::Child => ("authors", "books", RelationshipSide::Parent, "title", "pages"),
                };
                let keys: Vec<String> = relationships
                    .iter()
                    .filter(|relationship| relationship.has_column(side))
                    .map(|relationship| {
                        if side == RelationshipSide::Parent {
                            relationship.key.clone()
                        } else {
                            relationship.two_way_key.clone()
                        }
                    })
                    .map(Option::unwrap_or_default)
                    .collect();
                if !keys.is_empty() {
                    let attributes: Vec<String> = keys.iter().cloned().chain([second.to_owned()]).collect();
                    let orders = keys.iter().map(|_| desc()).chain([asc()]).collect();
                    database
                        .create_index(
                            survivor,
                            Index::key("with_relationship", attributes, Vec::new(), orders).unwrap(),
                        )
                        .await
                        .expect(case);
                }
                database
                    .create_index(survivor, Index::key("by_first", [first], Vec::new(), Vec::new()).unwrap())
                    .await
                    .expect(case);
                if !keys.is_empty() {
                    let attributes: Vec<String> = [first.to_owned()].into_iter().chain(keys.iter().cloned()).collect();
                    let lengths = [Some(32)].into_iter().chain(keys.iter().map(|_| None)).collect();
                    database
                        .create_index(
                            survivor,
                            Index::unique("unique_relationship", attributes, lengths, Vec::new()).unwrap(),
                        )
                        .await
                        .expect(case);
                }

                database.delete_collection(deleted_collection).await.expect(case);

                let collections = database.authorization().skip(database.list_collections(100, 0)).await.expect(case);
                assert_eq!(
                    collections.iter().map(|collection| collection.id().to_owned()).collect::<Vec<_>>(),
                    [survivor],
                    "{case}: the deleted collection and any junction are gone"
                );
                assert_eq!(
                    attribute_keys(&database, survivor).await,
                    [first, second],
                    "{case}: the survivor keeps no relationship attribute"
                );
                let expected: &[&str] =
                    if keys.is_empty() { &["by_first"] } else { &["with_relationship", "by_first"] };
                assert_eq!(
                    index_keys(&database, survivor).await,
                    expected,
                    "{case}: relationship and unique indexes over a removed key are deleted"
                );
                assert_eq!(index_attributes(&database, survivor, "by_first").await, [first], "{case}");

                if !keys.is_empty() {
                    let shrunk = index(&database, survivor, "with_relationship").await.expect(case);
                    assert_eq!(shrunk.attributes, [second], "{case}");
                    assert_eq!(shrunk.orders, [asc()], "{case}: the order of the remaining attribute is kept");
                }

                if engine == Engine::Sqlite {
                    let kept: Vec<String> = schema_index_ids(&database, survivor)
                        .await
                        .into_iter()
                        .filter(|id| !id.starts_with('_'))
                        .collect();
                    let expected: &[&str] =
                        if keys.is_empty() { &["by_first"] } else { &["by_first", "with_relationship"] };
                    assert_eq!(kept, expected, "{case}: the engine holds only the kept indexes");
                    assert_eq!(
                        schema_columns(&database, survivor, "with_relationship").await,
                        (!keys.is_empty()).then(|| vec![second.to_owned()]),
                        "{case}"
                    );
                }
            }
        }
    });
}

#[test]
fn deleting_a_self_referencing_collection_shrinks_only_the_other_collection() {
    block_on(async {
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
        for engine in ENGINES {
            for (row, relationship, valued) in rows.clone() {
                let case = &format!("{engine:?} {row}");
                let database = database(engine).await;
                database.create_relationship("books", relationship).await.expect(case);
                database
                    .create_relationship(
                        "books",
                        Relationship::one_to_many("authors").two_way(true).key("authors").two_way_key("book"),
                    )
                    .await
                    .expect(case);
                database
                    .create_index(
                        "books",
                        Index::unique("link_title", [valued, "title"], Vec::new(), Vec::new()).unwrap(),
                    )
                    .await
                    .expect(case);
                database
                    .create_index("authors", Index::key("book_name", ["book", "name"], Vec::new(), Vec::new()).unwrap())
                    .await
                    .expect(case);
                for book in [
                    doc(&[(document::ID, "root"), ("title", "Root")]),
                    doc(&[(document::ID, "middle"), ("title", "Same"), (valued, "root")]),
                    doc(&[(document::ID, "leaf"), ("title", "Same"), (valued, "middle")]),
                ] {
                    database.create_document("books", book).await.expect(case);
                }
                database
                    .create_document("authors", doc(&[(document::ID, "ada"), ("name", "Ada"), ("book", "leaf")]))
                    .await
                    .expect(case);

                database.delete_collection("books").await.expect(case);

                assert!(
                    database.silent(database.find_collection("books")).await.expect(case).is_none(),
                    "{case}: the indexes of the deleted collection are never rebuilt into a duplicate"
                );
                assert_eq!(attribute_keys(&database, "authors").await, ["name"], "{case}");
                assert_eq!(index_keys(&database, "authors").await, ["book_name"], "{case}");
                assert_eq!(index_attributes(&database, "authors", "book_name").await, ["name"], "{case}");
                assert_eq!(
                    database.count("authors", Vec::new(), None).await.expect(case),
                    1,
                    "{case}: the related documents are kept"
                );

                if engine == Engine::Sqlite {
                    assert_eq!(
                        schema_columns(&database, "authors", "book_name").await,
                        Some(vec!["name".to_owned()]),
                        "{case}"
                    );
                    assert_eq!(schema_columns(&database, "authors", "_index_book").await, None, "{case}");
                }
            }
        }
    });
}
