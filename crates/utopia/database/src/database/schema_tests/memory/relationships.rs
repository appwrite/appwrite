//! PHP: the Memory cases of `Relationships\RelationshipSchemaTest` that need
//! an intercepting adapter or read Memory's own storage (those that run on
//! Memory and SQLite alike are in `tests/index_shrink.rs`), and the Memory
//! versions of the stub tests that needed integer sequences.
//! `testAOneWayFlipWhoseFailedRenameCannotBeInspectedRestoresTheChildIndexes`
//! runs on SQLite in PHP; here it runs on Memory with schema introspection.
//! `an_engine_error_inspecting_a_failed_rename_is_reported_and_restores_the_child_indexes`
//! has no PHP test: it proves an engine error from the schema read is
//! reported, as PHP's `\Error` escapes the `catch (Exception)` of
//! `relationshipColumnsLeft()`.
//! `testAFailedJunctionPurgeWhoseSchemaRenameCannotBeReversedIsAnIncompleteRollback`
//! is ported as a failed write of the junction's second definition, the
//! step before the purge, since a cache purge cannot be aimed at the
//! junction because the cache sees only hashed keys.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use utopia_query::OrderDirection;

use super::attributes::indexed_attributes;
use super::{attribute_keys, collection, index_keys, lists, memory, runtime};
use crate::adapter::memory::Memory;
use crate::adapter::memory::store::key_text;
use crate::adapter::{Adapter as _, Relationships as _};
use crate::attribute::Attribute;
use crate::capability::Capability;
use crate::collection::Collection;
use crate::database::testing::{Call, Reply, block_on};
use crate::database::testing_intercepted::Intercepted;
use crate::database::{Database, Hook, METADATA};
use crate::document::{self, Document};
use crate::error::{Error, Kind};
use crate::event::Event;
use crate::hook::relationships::Relationships;
use crate::index::Index;
use crate::permission::Permission;
use crate::relationship::{Relationship, RelationshipSide, Update};
use crate::role::Role;
use crate::value::{Array, Str, Value};

/// `books` and `authors` with the relationships hook (`prepare()`).
async fn library() -> (Arc<Intercepted>, Database) {
    let (adapter, db) = memory().await;
    db.add_hook(Hook::Relationships(Arc::new(Relationships::default()))).unwrap();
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
        db.create_collection(definition).await.unwrap();
    }
    (adapter, db)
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
        .find(|attribute| attribute.key == key)
        .and_then(|attribute| attribute.relationship.clone())
        .unwrap_or_else(|| panic!("{collection} has no relationship {key}"))
}

async fn index(db: &Database, collection: &str, key: &str) -> Option<Index> {
    db.get_collection(collection).await.unwrap().indexes().unwrap().iter().find(|index| index.key == key).cloned()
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
        assert!(error.previous().is_some_and(|previous| previous.is_a(Kind::NotFound)));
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
        assert_eq!(found.iter().map(|document| document.id().to_owned()).collect::<Vec<_>>(), ["notes"]);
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
                .map(|(books, authors)| format!("_{books}_{authors}"))
                .unwrap();
            let mut junction_keys = attribute_keys(&db, &junction).await;
            junction_keys.sort();
            assert_eq!(junction_keys, ["works", "writers"]);
        }
    });
}

/// Whether a metadata write of `id` leaves out the attribute `key`.
fn drops_from(call: &Call, id: &str, key: &str) -> bool {
    match call {
        Call::UpdateDocument { collection, id: written, document, .. }
            if collection.id() == METADATA && written == id =>
        {
            !Collection::from_document(document)
                .ok()
                .and_then(|definition| {
                    definition
                        .attributes()
                        .ok()
                        .map(|attributes| attributes.iter().any(|attribute| attribute.key == key))
                })
                .unwrap_or(true)
        }
        _ => false,
    }
}

#[test]
fn restoring_the_indexes_of_a_failed_drop_fires_no_index_events() {
    block_on(async {
        for (refuse, expected) in [(true, Kind::Refused), (false, Kind::Runtime)] {
            let (adapter, db) = library().await;
            db.create_relationship("books", many_to_one()).await.unwrap();
            let recorder = crate::database::testing_memory::Recorder::new();
            db.add_hook(Hook::lifecycle(recorder.clone())).unwrap();
            adapter.on(move |call| {
                matches!(call, Call::DeleteRelationship { .. }).then(|| {
                    if refuse { Reply::Bool(false) } else { Reply::Error(runtime("the engine failed the drop")) }
                })
            });

            let error = db.delete_relationship("books", "author").await.unwrap_err();

            assert_eq!(error.kind(), expected);
            assert!(
                recorder.received(Event::IndexCreate).is_empty(),
                "the restore fired an index_create with no matching index_delete"
            );
            assert!(recorder.received(Event::IndexDelete).is_empty());
            assert_eq!(index(&db, "books", "_index_author").await.unwrap().attributes, ["author"]);
        }
    });
}

#[test]
fn a_failed_definition_write_on_delete_keeps_its_error_when_the_rollback_fails() {
    block_on(async {
        let (adapter, db) = library().await;
        let many = Relationship::many_to_many("authors").two_way(true).key("writers").two_way_key("works");
        db.create_relationship("books", many).await.unwrap();
        adapter.on(|call| match call {
            call if drops_from(call, "books", "writers") => {
                Some(Reply::Error(runtime("the definitions could not be written")))
            }
            Call::CreateRelationship { .. } => Some(Reply::Error(runtime("the relationship could not be recreated"))),
            Call::CreateDocument { collection, .. } if collection.id() == METADATA => {
                Some(Reply::Error(runtime("the junction definition could not be restored")))
            }
            _ => None,
        });

        let error = db.delete_relationship("books", "writers").await.unwrap_err();

        assert_eq!(
            (error.kind(), error.message()),
            (
                Kind::Database,
                "Failed to persist metadata after retries for relationship deletion 'writers': the definitions could not be written"
            )
        );
        assert_eq!(
            error.previous().map(|previous| (previous.kind(), previous.message())),
            Some((Kind::Runtime, "the definitions could not be written"))
        );
        adapter.off();
        assert!(attribute_keys(&db, "books").await.contains(&"writers".to_owned()));
    });
}

#[test]
fn a_failed_definition_write_on_delete_reports_the_indexes_it_cannot_restore() {
    block_on(async {
        let (adapter, db) = library().await;
        db.create_relationship("books", many_to_one()).await.unwrap();
        adapter.on(|call| match call {
            call if drops_from(call, "books", "author") => {
                Some(Reply::Error(runtime("the definitions could not be written")))
            }
            Call::CreateIndex { .. } => Some(Reply::Error(runtime("the index could not be restored"))),
            _ => None,
        });

        let error = db.delete_relationship("books", "author").await.unwrap_err();

        let metadata = "Failed to persist metadata after retries for relationship deletion 'author': the definitions could not be written";
        assert_eq!(error.kind(), Kind::Database);
        assert_eq!(
            error.message(),
            format!(
                "Failed to restore the indexes of 'books' (rollback incomplete): the index could not be restored | Cause: {metadata}"
            )
        );
        let previous = error.previous().expect("the metadata failure is chained");
        assert_eq!((previous.kind(), previous.message()), (Kind::Database, metadata));
        assert_eq!(
            previous.previous().map(|cause| (cause.kind(), cause.message())),
            Some((Kind::Runtime, "the definitions could not be written"))
        );
        adapter.off();
        assert!(attribute_keys(&db, "books").await.contains(&"author".to_owned()));
    });
}

/// `testAFailedDeleteLeavesEveryIndexAsItWas()`: the `skipped`-th call of
/// `method` after the setup fails.
async fn a_failed_delete_leaves_every_index_as_it_was(method: &'static str, skipped: usize) {
    let (adapter, db) = library().await;
    db.create_relationship("books", many_to_one()).await.unwrap();
    let ordered = |key: &str, attributes: [&str; 2], lengths, orders| Index::key(key, attributes, lengths, orders);
    db.create_index(
        "books",
        Index::key("by_author", ["author"], Vec::new(), vec![Some(OrderDirection::Desc)]).unwrap(),
    )
    .await
    .unwrap();
    db.create_index("books", Index::unique("title_author", ["title", "author"], Vec::new(), Vec::new()).unwrap())
        .await
        .unwrap();
    let author_title = ordered(
        "author_title",
        ["author", "title"],
        vec![None, Some(32)],
        vec![Some(OrderDirection::Asc), Some(OrderDirection::Desc)],
    );
    db.create_index("books", author_title.unwrap()).await.unwrap();
    seed_authors(&db).await;
    for (id, author) in [("notes", "ada"), ("letters", "grace")] {
        db.create_document("books", doc(&[(document::ID, id), ("title", "Notes"), ("author", author)])).await.unwrap();
    }
    let indexes = db.get_collection("books").await.unwrap().indexes().unwrap().to_vec();
    let failure = runtime(&format!("the engine failed {method}"));
    let thrown = failure.clone();
    let seen = Arc::new(AtomicUsize::new(0));
    let calls = seen.clone();
    adapter.on(move |call| {
        (call.method() == method && calls.fetch_add(1, Ordering::SeqCst) == skipped)
            .then(|| Reply::Error(thrown.clone()))
    });

    let error = db.delete_relationship("books", "author").await.unwrap_err();

    adapter.off();
    assert!(seen.load(Ordering::SeqCst) > skipped, "{method}: the failure was injected");
    assert!(error.message().contains(failure.message()), "{method}: {}", error.message());
    assert!(attribute_keys(&db, "books").await.contains(&"author".to_owned()), "{method}");
    assert!(attribute_keys(&db, "authors").await.contains(&"books".to_owned()), "{method}");
    assert_eq!(
        db.get_collection("books").await.unwrap().indexes().unwrap(),
        indexes.as_slice(),
        "{method}: every index is back as it was, in its place"
    );
    let copy = doc(&[(document::ID, "copy"), ("title", "Notes"), ("author", "ada")]);
    let refused = db.create_document("books", copy).await.unwrap_err();
    assert!(refused.is_a(Kind::Duplicate), "{method}: the unique index is back in the engine, got {refused:?}");
}

#[test]
fn a_failed_rebuild_of_a_pruned_index_leaves_every_index_as_it_was() {
    block_on(a_failed_delete_leaves_every_index_as_it_was("createIndex", 0));
}

#[test]
fn a_failed_drop_of_the_second_pruned_index_leaves_every_index_as_it_was() {
    block_on(a_failed_delete_leaves_every_index_as_it_was("deleteIndex", 1));
}

#[test]
fn a_failed_drop_of_the_relationship_leaves_every_index_as_it_was() {
    block_on(a_failed_delete_leaves_every_index_as_it_was("deleteRelationship", 0));
}

#[test]
fn a_failed_reread_on_delete_restores_the_shrunk_indexes() {
    block_on(async {
        let (adapter, db) = library().await;
        db.create_relationship("books", many_to_one()).await.unwrap();
        db.create_index("books", Index::unique("title_author", ["title", "author"], Vec::new(), Vec::new()).unwrap())
            .await
            .unwrap();
        seed_authors(&db).await;
        for (id, author) in [("notes", "ada"), ("letters", "grace")] {
            db.create_document("books", doc(&[(document::ID, id), ("title", "Notes"), ("author", author)]))
                .await
                .unwrap();
        }
        let indexes = db.get_collection("books").await.unwrap().indexes().unwrap().to_vec();
        let failure = runtime("the definition could not be reread");
        let thrown = failure.clone();
        let dropped = Arc::new(AtomicBool::new(false));
        let reread = Arc::new(AtomicBool::new(false));
        let (dropping, rereading) = (dropped.clone(), reread.clone());
        adapter.on(move |call| match call {
            Call::DeleteIndex { .. } => {
                dropping.store(true, Ordering::SeqCst);
                None
            }
            Call::GetDocument { collection, id, .. }
                if collection.id() == METADATA
                    && id == "books"
                    && dropping.load(Ordering::SeqCst)
                    && !rereading.swap(true, Ordering::SeqCst) =>
            {
                Some(Reply::Error(thrown.clone()))
            }
            _ => None,
        });

        let error = db.delete_relationship("books", "author").await.unwrap_err();

        adapter.off();
        assert!(dropped.load(Ordering::SeqCst), "an index was dropped before the reread");
        assert!(reread.load(Ordering::SeqCst), "the reread failed");
        assert_eq!((error.kind(), error.message()), (failure.kind(), failure.message()));
        assert!(attribute_keys(&db, "books").await.contains(&"author".to_owned()));
        assert!(attribute_keys(&db, "authors").await.contains(&"books".to_owned()));
        assert_eq!(db.get_collection("books").await.unwrap().indexes().unwrap(), indexes.as_slice());
        let copy = doc(&[(document::ID, "copy"), ("title", "Notes"), ("author", "ada")]);
        let refused = db.create_document("books", copy).await.unwrap_err();
        assert!(refused.is_a(Kind::Duplicate), "the shrunk unique index is back in the engine, got {refused:?}");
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

async fn seed_authors(db: &Database) {
    for (id, name) in [("ada", "Ada"), ("grace", "Grace")] {
        db.create_document("authors", doc(&[(document::ID, id), ("name", name)])).await.unwrap();
    }
}

async fn junction(db: &Database, parent: &str, child: &str) -> String {
    let sequence = async |collection: &str| {
        db.get_collection(collection).await.unwrap().sequence().map(crate::value::to_text).unwrap()
    };
    format!("_{}_{}", sequence(parent).await, sequence(child).await)
}

#[test]
fn a_two_way_self_relationship_is_created_renamed_and_deleted_on_its_one_collection() {
    block_on(async {
        let cases = [
            (Relationship::many_to_one("books").two_way(true).key("parent").two_way_key("children"), true),
            (Relationship::many_to_many("books").two_way(true).key("cites").two_way_key("cited"), false),
        ];
        for (self_relationship, indexed) in cases {
            let (_, db) = library().await;
            let key = self_relationship.key.clone().unwrap();
            let two_way_key = self_relationship.two_way_key.clone().unwrap();
            let (new_key, new_two_way_key) = (format!("new_{key}"), format!("new_{two_way_key}"));

            db.create_relationship("books", self_relationship.clone()).await.unwrap();
            assert_eq!(attribute_keys(&db, "books").await, ["title", key.as_str(), two_way_key.as_str()]);
            assert_eq!(relationship(&db, "books", &two_way_key).await.two_way_key.as_deref(), Some(key.as_str()));
            assert_eq!(attribute_keys(&db, "authors").await, ["name"], "the other collection is untouched");
            let junction = junction(&db, "books", "books").await;
            if indexed {
                assert_eq!(index(&db, "books", &format!("_index_{key}")).await.unwrap().attributes, [key.as_str()]);
            } else {
                let mut junction_keys = attribute_keys(&db, &junction).await;
                junction_keys.sort();
                assert_eq!(junction_keys, [two_way_key.as_str(), key.as_str()]);
            }

            let update =
                Update { key: Some(new_key.clone()), two_way_key: Some(new_two_way_key.clone()), ..Update::default() };
            db.update_relationship("books", &key, update).await.unwrap();
            assert_eq!(attribute_keys(&db, "books").await, ["title", new_key.as_str(), new_two_way_key.as_str()]);
            assert_eq!(
                relationship(&db, "books", &new_two_way_key).await.two_way_key.as_deref(),
                Some(new_key.as_str())
            );
            if indexed {
                let renamed = format!("_index_{new_key}");
                assert_eq!(index(&db, "books", &renamed).await.unwrap().attributes, [new_key.as_str()]);
                assert!(index(&db, "books", &format!("_index_{key}")).await.is_none());
            }

            db.delete_relationship("books", &new_key).await.unwrap();
            assert_eq!(attribute_keys(&db, "books").await, ["title"]);
            assert!(index_keys(&db, "books").await.is_empty());
            assert!(db.find_collection(&junction).await.unwrap().is_none(), "the junction is dropped");

            db.create_relationship("books", self_relationship).await.unwrap();
            db.delete_collection("books").await.unwrap();
            assert!(db.find_collection("books").await.unwrap().is_none());
        }
    });
}

#[test]
fn equal_keys_of_a_self_relationship_are_refused_on_create_and_update() {
    block_on(async {
        let (_, db) = library().await;
        let self_relationship = Relationship::many_to_one("books").two_way(true).key("parent").two_way_key("children");

        for refused in [self_relationship.clone().key("link").two_way_key("LINK"), Relationship::many_to_one("books")] {
            let error = db.create_relationship("books", refused).await.unwrap_err();
            assert_eq!((error.kind(), error.message()), (Kind::Duplicate, "Related attribute already exists"));
        }
        assert_eq!(attribute_keys(&db, "books").await, ["title"], "a refused relationship adds no attribute");

        db.create_relationship("books", self_relationship).await.unwrap();
        let update = Update { key: Some("link".to_owned()), two_way_key: Some("Link".to_owned()), ..Update::default() };
        let error = db.update_relationship("books", "parent", update).await.unwrap_err();
        assert_eq!((error.kind(), error.message()), (Kind::Duplicate, "Related attribute already exists"));
        assert_eq!(attribute_keys(&db, "books").await, ["title", "parent", "children"]);
    });
}

#[test]
fn deleting_a_self_referencing_collection_deletes_its_relationships_once() {
    block_on(async {
        for self_relationship in [
            Relationship::one_to_one("books").two_way(true).key("next").two_way_key("previous"),
            Relationship::one_to_many("books").two_way(true).key("children").two_way_key("parent"),
            Relationship::many_to_one("books").two_way(true).key("parent").two_way_key("children"),
            Relationship::many_to_many("books").two_way(true).key("cites").two_way_key("cited"),
        ] {
            let (adapter, db) = library().await;
            db.create_relationship("books", self_relationship).await.unwrap();
            let authored = Relationship::one_to_many("authors").two_way(true).key("authors").two_way_key("book");
            db.create_relationship("books", authored).await.unwrap();

            db.delete_collection("books").await.unwrap();

            assert!(db.find_collection("books").await.unwrap().is_none());
            assert_eq!(attribute_keys(&db, "authors").await, ["name"]);
            assert!(index_keys(&db, "authors").await.is_empty());
            assert_eq!(adapter.count("deleteRelationship"), 2);
        }
    });
}

#[test]
fn renaming_a_relationship_key_in_memory_keeps_its_composite_unique_index_enforced() {
    block_on(async {
        let (adapter, _) = memory().await;
        let memory = adapter.memory();
        for (id, attribute) in [("books", "title"), ("authors", "name")] {
            memory.create_collection(id, &[Attribute::string(attribute, 64)], &[]).await.unwrap();
        }
        memory.create_relationship("books", &many_to_one()).await.unwrap();
        let unique = Index::unique("unique_author_title", ["author", "title"], Vec::new(), Vec::new()).unwrap();
        memory.create_index("books", &unique, &[], &[]).await.unwrap();

        memory.update_relationship("books", &many_to_one(), RelationshipSide::Parent, &rename("writer")).await.unwrap();
        assert_eq!(
            indexed_attributes(memory, "books", "unique_author_title"),
            Some(vec!["writer".into(), "title".into()])
        );

        let books = collection("books", Vec::new(), Vec::new());
        let book = |id: &str, title: &str| {
            let mut book = doc(&[(document::ID, id), ("writer", "ada"), ("title", title)]);
            book.set(document::PERMISSIONS, Value::Array(Array::new())).unwrap();
            book
        };
        memory.create_document(&books, book("notes", "Notes")).await.unwrap();
        memory.create_document(&books, book("sketches", "Sketches")).await.unwrap();
        let error = memory.create_document(&books, book("copy", "Notes")).await.unwrap_err();
        assert!(error.is_a(Kind::Duplicate), "the renamed key still holds the unique pair: {error:?}");
    });
}

#[test]
fn a_rolled_back_relationship_rename_restores_the_indexed_field_as_declared() {
    block_on(async {
        let (adapter, _) = memory().await;
        let memory = adapter.memory();
        for (id, attribute) in [("books", "title"), ("authors", "name")] {
            memory.create_collection(id, &[Attribute::string(attribute, 64)], &[]).await.unwrap();
        }
        memory.create_relationship("books", &many_to_one()).await.unwrap();
        let unique = Index::unique("unique_author_title", ["author", "title"], Vec::new(), Vec::new()).unwrap();
        memory.create_index("books", &unique, &[], &[]).await.unwrap();
        memory.start_transaction().await.unwrap();

        memory.update_relationship("books", &many_to_one(), RelationshipSide::Parent, &rename("writer")).await.unwrap();
        assert_eq!(
            indexed_attributes(memory, "books", "unique_author_title"),
            Some(vec!["writer".to_owned(), "title".to_owned()])
        );
        memory.rollback_transaction().await.unwrap();

        assert_eq!(
            indexed_attributes(memory, "books", "unique_author_title"),
            Some(vec!["author".to_owned(), "title".to_owned()]),
            "the rollback restores the relationship key as the index declared it"
        );
    });
}

/// The indexes Memory holds for `collection`, with their attributes, by key
/// (`$this->data[$this->key($collection)]['indexes']`).
pub(super) fn engine_indexes(memory: &Memory, collection: &str) -> Vec<(String, Vec<String>)> {
    let data = memory.data();
    let Some(Value::Array(stored)) = data.get_str(&memory.storage_key(collection)) else {
        return Vec::new();
    };
    let Some(Value::Array(indexes)) = stored.get_str("indexes") else {
        return Vec::new();
    };
    let mut held: Vec<(String, Vec<String>)> = indexes
        .keys()
        .map(key_text)
        .map(|key| {
            let attributes = indexed_attributes(memory, collection, &key).unwrap_or_default();
            (key, attributes)
        })
        .collect();
    held.sort();
    held
}

#[test]
fn a_one_way_flip_the_adapter_refuses_to_rename_keeps_the_child_indexes() {
    block_on(async {
        let (adapter, db) = library().await;
        let one_to_one = Relationship::one_to_one("authors").key("author").two_way(true).two_way_key("book");
        db.create_relationship("books", one_to_one).await.unwrap();
        db.create_index("authors", Index::key("name_book", ["name", "book"], Vec::new(), Vec::new()).unwrap())
            .await
            .unwrap();
        let indexes = db.get_collection("authors").await.unwrap().indexes().unwrap().to_vec();
        let held = engine_indexes(adapter.memory(), "authors");
        adapter.on(|call| matches!(call, Call::UpdateRelationship { .. }).then_some(Reply::Bool(false)));

        let flip = Update { key: Some("writer".to_owned()), two_way: Some(false), ..Update::default() };
        let error = db.update_relationship("books", "author", flip).await.unwrap_err();

        assert_eq!((error.kind(), error.message()), (Kind::Refused, "Failed to update relationship 'author'"));
        adapter.off();
        assert!(relationship(&db, "authors", "book").await.two_way);
        assert_eq!(db.get_collection("authors").await.unwrap().indexes().unwrap(), indexes.as_slice());
        assert_eq!(engine_indexes(adapter.memory(), "authors"), held);
    });
}

fn owned_library() -> Relationship {
    Relationship::one_to_one("authors").two_way(true).key("library").two_way_key("owner")
}

fn written_works() -> Relationship {
    Relationship::many_to_many("authors").two_way(true).key("writers").two_way_key("works")
}

fn authors_of() -> Update {
    Update { key: Some("authors_of".to_owned()), two_way_key: Some("written".to_owned()), ..Update::default() }
}

/// What each `updateRelationship()` call renamed, as `relationship key ->
/// update key` (PHP's `$renames`), and fails each one after the first with
/// `the schema rename could not be reversed`.
fn record_rename(call: &Call, renames: &Mutex<Vec<String>>) -> Option<Reply> {
    let Call::UpdateRelationship { relationship, update, .. } = call else {
        return None;
    };
    let mut renames = renames.lock().unwrap();
    renames.push(format!(
        "{}->{}",
        relationship.key.as_deref().unwrap_or_default(),
        update.key.as_deref().unwrap_or_default()
    ));
    (renames.len() > 1).then(|| Reply::Error(runtime("the schema rename could not be reversed")))
}

/// The metadata write of `call`: the id of the collection written, and its
/// definition.
fn metadata_write(call: &Call) -> Option<(&str, &Document)> {
    match call {
        Call::UpdateDocument { collection, id, document, .. } if collection.id() == METADATA => {
            Some((id.as_str(), document))
        }
        _ => None,
    }
}

#[test]
fn a_failed_index_rename_after_a_one_way_flip_undoes_exactly_the_schema_rename() {
    block_on(async {
        let (adapter, db) = library().await;
        db.create_relationship("books", owned_library()).await.unwrap();
        db.delete_index("books", "_index_library").await.unwrap();
        adapter.clear_calls();

        let flip = Update {
            key: Some("shelf".to_owned()),
            two_way_key: Some("keeper".to_owned()),
            two_way: Some(false),
            ..Update::default()
        };
        let error = db.update_relationship("books", "library", flip).await.unwrap_err();
        assert_eq!(error.message(), "Failed to update relationship indexes for 'library': Index not found");

        let some = |key: &str| Some(key.to_owned());
        let calls: Vec<_> = adapter
            .calls_of("updateRelationship")
            .into_iter()
            .filter_map(|call| match call {
                Call::UpdateRelationship { relationship, update, .. } => {
                    Some((relationship.key, relationship.two_way_key, update.key, update.two_way_key, update.two_way))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            calls,
            [
                (some("library"), some("owner"), some("shelf"), some("keeper"), Some(false)),
                (some("shelf"), some("keeper"), some("library"), some("owner"), Some(false)),
            ],
            "the undo reverses the forward rename with the same direction, so it moves no field the forward call left"
        );
        assert!(relationship(&db, "books", "library").await.two_way);
    });
}

#[test]
fn a_schema_rename_the_adapter_refuses_to_reverse_is_an_incomplete_rollback() {
    block_on(async {
        let (adapter, db) = library().await;
        db.create_relationship("books", owned_library()).await.unwrap();
        db.delete_index("books", "_index_library").await.unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let counted = calls.clone();
        adapter.on(move |call| {
            (matches!(call, Call::UpdateRelationship { .. }) && counted.fetch_add(1, Ordering::SeqCst) > 0)
                .then_some(Reply::Bool(false))
        });

        let error = db.update_relationship("books", "library", rename("shelf")).await.unwrap_err();

        assert_eq!(
            (error.kind(), error.message()),
            (
                Kind::Database,
                "Failed to restore relationship 'library' (rollback incomplete): Failed to rename relationship 'shelf' back to 'library' | Cause: Index not found"
            )
        );
        assert!(error.previous().is_some_and(|previous| previous.is_a(Kind::NotFound)));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    });
}

#[test]
fn an_index_restore_that_fails_after_a_refused_undo_is_reported_with_it() {
    block_on(async {
        let (adapter, db) = library().await;
        db.create_relationship("books", owned_library()).await.unwrap();
        db.create_index("authors", Index::unique("name_owner", ["name", "owner"], Vec::new(), Vec::new()).unwrap())
            .await
            .unwrap();
        db.delete_index("books", "_index_library").await.unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let counted = calls.clone();
        adapter.on(move |call| match call {
            Call::UpdateRelationship { .. } => {
                (counted.fetch_add(1, Ordering::SeqCst) > 0).then_some(Reply::Bool(false))
            }
            Call::CreateIndex { index, .. } if index.key == "name_owner" => {
                Some(Reply::Error(runtime("the unique index could not be rebuilt")))
            }
            _ => None,
        });

        let flip = Update { key: Some("shelf".to_owned()), two_way: Some(false), ..Update::default() };
        let error = db.update_relationship("books", "library", flip).await.unwrap_err();

        assert_eq!(
            error.message(),
            "Failed to restore relationship 'library' (rollback incomplete): Failed to rename relationship 'shelf' back to 'library' | Failed to restore the indexes of 'authors' (rollback incomplete): the unique index could not be rebuilt | Cause: Index not found"
        );
        let previous = error.previous().expect("the index rename failure is chained");
        assert_eq!((previous.kind(), previous.message()), (Kind::NotFound, "Index not found"));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    });
}

#[test]
fn a_one_way_flip_whose_failed_rename_cannot_be_inspected_restores_the_child_indexes() {
    block_on(async {
        let (adapter, db) = library().await;
        let one_to_one = Relationship::one_to_one("authors").key("author").two_way(true).two_way_key("book");
        db.create_relationship("books", one_to_one).await.unwrap();
        db.create_index(
            "authors",
            Index::unique("unique_name_book", ["name", "book"], Vec::new(), Vec::new()).unwrap(),
        )
        .await
        .unwrap();
        let indexes = db.get_collection("authors").await.unwrap().indexes().unwrap().to_vec();
        let held = engine_indexes(adapter.memory(), "authors");
        adapter.support(Capability::SchemaIntrospection);
        let unreadable = Arc::new(AtomicBool::new(false));
        let flag = unreadable.clone();
        adapter.on(move |call| match call {
            Call::UpdateRelationship { .. } => {
                flag.store(true, Ordering::SeqCst);
                Some(Reply::Error(runtime("the engine failed the rename")))
            }
            Call::SchemaAttributes { .. } if flag.swap(false, Ordering::SeqCst) => {
                Some(Reply::Error(runtime("the schema could not be read")))
            }
            _ => None,
        });

        let flip = Update { key: Some("writer".to_owned()), two_way: Some(false), ..Update::default() };
        let error = db.update_relationship("books", "author", flip).await.unwrap_err();

        assert_eq!(
            (error.kind(), error.message()),
            (Kind::Database, "Failed to update relationship 'author': the engine failed the rename")
        );
        assert_eq!(error.previous().map(Error::message), Some("the engine failed the rename"));
        adapter.off();
        assert!(relationship(&db, "authors", "book").await.two_way);
        assert_eq!(db.get_collection("authors").await.unwrap().indexes().unwrap(), indexes.as_slice());
        assert_eq!(engine_indexes(adapter.memory(), "authors"), held);
    });
}

#[test]
fn an_engine_error_inspecting_a_failed_rename_is_reported_and_restores_the_child_indexes() {
    block_on(async {
        let (adapter, db) = library().await;
        let one_to_one = Relationship::one_to_one("authors").key("author").two_way(true).two_way_key("book");
        db.create_relationship("books", one_to_one).await.unwrap();
        db.create_index(
            "authors",
            Index::unique("unique_name_book", ["name", "book"], Vec::new(), Vec::new()).unwrap(),
        )
        .await
        .unwrap();
        let indexes = db.get_collection("authors").await.unwrap().indexes().unwrap().to_vec();
        let held = engine_indexes(adapter.memory(), "authors");
        adapter.support(Capability::SchemaIntrospection);
        let unreadable = Arc::new(AtomicBool::new(false));
        let flag = unreadable.clone();
        adapter.on(move |call| match call {
            Call::UpdateRelationship { .. } => {
                flag.store(true, Ordering::SeqCst);
                Some(Reply::Error(runtime("the engine failed the rename")))
            }
            Call::SchemaAttributes { .. } if flag.swap(false, Ordering::SeqCst) => {
                Some(Reply::Error(Error::new(Kind::TypeError, "the schema read was given the wrong type")))
            }
            _ => None,
        });

        let flip = Update { key: Some("writer".to_owned()), two_way: Some(false), ..Update::default() };
        let error = db.update_relationship("books", "author", flip).await.unwrap_err();

        assert_eq!(
            (error.kind(), error.message()),
            (Kind::Database, "Failed to update relationship 'author': the schema read was given the wrong type")
        );
        let previous = error.previous().expect("the engine error is chained");
        assert_eq!(
            (previous.kind(), previous.message()),
            (Kind::TypeError, "the schema read was given the wrong type")
        );
        adapter.off();
        assert!(relationship(&db, "authors", "book").await.two_way);
        assert_eq!(db.get_collection("authors").await.unwrap().indexes().unwrap(), indexes.as_slice());
        assert_eq!(engine_indexes(adapter.memory(), "authors"), held);
    });
}

#[test]
fn a_failed_junction_index_rename_is_an_incomplete_rollback_when_every_rollback_step_fails() {
    block_on(async {
        let (adapter, db) = library().await;
        db.create_relationship("books", written_works()).await.unwrap();
        let junction = junction(&db, "books", "authors").await;
        db.delete_index(&junction, "_index_works").await.unwrap();
        let renames = Arc::new(Mutex::new(Vec::new()));
        let rollbacks = Arc::new(Mutex::new(Vec::<String>::new()));
        let (recorded, failed) = (renames.clone(), rollbacks.clone());
        adapter.on(move |call| {
            if let Some(reply) = record_rename(call, &recorded) {
                return Some(reply);
            }
            let rolling_back = recorded.lock().unwrap().len() > 1;
            let step = match call {
                Call::RenameIndex { old, new, .. } if rolling_back && new == "_index_writers" => {
                    Some(format!("index {old}->{new}"))
                }
                _ => match metadata_write(call) {
                    Some(("books", document)) if rolling_back && !lists(document, "authors_of") => {
                        Some("books authors_of".to_owned())
                    }
                    Some(("authors", document)) if rolling_back && !lists(document, "written") => {
                        Some("authors written".to_owned())
                    }
                    Some((id, document)) if rolling_back && id.starts_with('_') => {
                        if !lists(document, "authors_of") {
                            Some("junction authors_of".to_owned())
                        } else if !lists(document, "written") {
                            Some("junction written".to_owned())
                        } else {
                            None
                        }
                    }
                    _ => None,
                },
            };
            let step = step?;
            let mut failed = failed.lock().unwrap();
            let reply = if step.starts_with("index ") {
                runtime("the index rename could not be reversed")
            } else {
                runtime("the definition could not be restored")
            };
            if failed.last() != Some(&step) {
                failed.push(step);
            }
            Some(Reply::Error(reply))
        });

        let error = db.update_relationship("books", "writers", authors_of()).await.unwrap_err();

        assert_eq!(
            error.message(),
            "Failed to restore relationship 'writers' (rollback incomplete): the schema rename could not be reversed | Cause: Index not found"
        );
        assert!(error.previous().is_some_and(|previous| previous.is_a(Kind::NotFound)));
        assert_eq!(*renames.lock().unwrap(), ["writers->authors_of", "authors_of->writers"]);
        assert_eq!(
            *rollbacks.lock().unwrap(),
            [
                "index _index_authors_of->_index_writers",
                "books authors_of",
                "authors written",
                "junction authors_of",
                "junction written"
            ],
            "every rollback step runs although each one fails"
        );
    });
}

#[test]
fn a_failed_junction_definition_write_whose_schema_rename_cannot_be_reversed_is_an_incomplete_rollback() {
    block_on(async {
        let (adapter, db) = library().await;
        db.create_relationship("books", written_works()).await.unwrap();
        let junction = junction(&db, "books", "authors").await;
        let renames = Arc::new(Mutex::new(Vec::new()));
        let rolling_back = Arc::new(AtomicBool::new(false));
        let (recorded, failed) = (renames.clone(), rolling_back.clone());
        adapter.on(move |call| {
            if let Some(reply) = record_rename(call, &recorded) {
                return Some(reply);
            }
            match metadata_write(call) {
                Some((id, document)) if id.starts_with('_') && lists(document, "written") => {
                    failed.store(true, Ordering::SeqCst);
                    Some(Reply::Error(runtime("the junction definition could not be written")))
                }
                Some(("books", document)) if failed.load(Ordering::SeqCst) && !lists(document, "authors_of") => {
                    Some(Reply::Error(runtime("the definition could not be restored")))
                }
                _ => None,
            }
        });

        let error = db.update_relationship("books", "writers", authors_of()).await.unwrap_err();

        let cause = "Failed to persist metadata after retries for attribute metadata update 'works': the junction definition could not be written";
        assert_eq!(
            error.message(),
            format!(
                "Failed to restore relationship 'writers' (rollback incomplete): the schema rename could not be reversed | Cause: {cause}"
            )
        );
        assert_eq!(error.previous().map(Error::message), Some(cause));
        adapter.off();
        assert_eq!(
            *renames.lock().unwrap(),
            ["writers->authors_of", "authors_of->writers"],
            "the schema rename is undone once, and its failure is reported with the junction write failure as its cause"
        );
        let mut junction_keys = attribute_keys(&db, &junction).await;
        junction_keys.sort();
        assert_eq!(junction_keys, ["works", "writers"], "the junction's renamed definition is restored");
        let authors = attribute_keys(&db, "authors").await;
        assert!(authors.contains(&"works".to_owned()));
        assert!(!authors.contains(&"written".to_owned()));
        assert!(
            attribute_keys(&db, "books").await.contains(&"authors_of".to_owned()),
            "the one restore that failed leaves its definition; the others still run"
        );
    });
}
