//! PHP: the Memory cases of `Relationships\RelationshipSchemaTest`, and the
//! Memory versions of the stub tests that needed integer sequences.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use utopia_query::OrderDirection;

use super::attributes::indexed_attributes;
use super::{attribute_keys, collection, index_keys, memory, runtime};
use crate::adapter::memory::Memory;
use crate::adapter::memory::store::key_text;
use crate::adapter::{Adapter as _, Relationships as _};
use crate::attribute::Attribute;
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

async fn assert_a_rename_follows_into_the_user_index(
    owner: &str,
    relationship: Relationship,
    collection: &str,
    key: &str,
    update: Update,
) {
    let (_, db) = library().await;
    db.create_relationship(owner, relationship).await.unwrap();
    db.create_index("books", Index::unique("author_title", ["author", "title"], Vec::new(), Vec::new()).unwrap())
        .await
        .unwrap();
    db.update_relationship(collection, key, update).await.unwrap();
    assert_eq!(index(&db, "books", "author_title").await.unwrap().attributes, ["writer", "title"]);
}

fn one_to_many() -> Relationship {
    Relationship::one_to_many("books").two_way(true).key("books").two_way_key("author")
}

fn rename_two_way(two_way_key: &str) -> Update {
    Update { two_way_key: Some(two_way_key.to_owned()), ..Update::default() }
}

#[test]
fn renaming_the_key_from_the_parent_renames_it_in_the_user_indexes() {
    block_on(assert_a_rename_follows_into_the_user_index("books", many_to_one(), "books", "author", rename("writer")));
}

#[test]
fn renaming_the_two_way_key_from_the_child_renames_it_in_the_user_indexes() {
    block_on(assert_a_rename_follows_into_the_user_index(
        "books",
        many_to_one(),
        "authors",
        "books",
        rename_two_way("writer"),
    ));
}

#[test]
fn renaming_the_two_way_key_from_the_parent_renames_it_in_the_user_indexes() {
    block_on(assert_a_rename_follows_into_the_user_index(
        "authors",
        one_to_many(),
        "authors",
        "books",
        rename_two_way("writer"),
    ));
}

#[test]
fn renaming_the_key_from_the_child_renames_it_in_the_user_indexes() {
    block_on(assert_a_rename_follows_into_the_user_index(
        "authors",
        one_to_many(),
        "books",
        "author",
        rename("writer"),
    ));
}

#[test]
fn a_user_index_with_the_relationship_prefix_follows_a_rename() {
    block_on(async {
        let (_, db) = library().await;
        db.create_relationship("books", many_to_one()).await.unwrap();
        db.create_index("books", Index::key("_index_custom", ["author", "title"], Vec::new(), Vec::new()).unwrap())
            .await
            .unwrap();
        db.update_relationship("books", "author", rename("writer")).await.unwrap();
        assert_eq!(index(&db, "books", "_index_custom").await.unwrap().attributes, ["writer", "title"]);
        assert_eq!(index(&db, "books", "_index_writer").await.unwrap().attributes, ["writer"]);
        db.delete_relationship("books", "writer").await.unwrap();
        assert!(!attribute_keys(&db, "books").await.contains(&"writer".to_owned()));
    });
}

async fn seed_authors(db: &Database) {
    for (id, name) in [("ada", "Ada"), ("grace", "Grace")] {
        db.create_document("authors", doc(&[(document::ID, id), ("name", name)])).await.unwrap();
    }
}

#[test]
fn a_unique_index_over_a_relationship_refuses_a_duplicate() {
    block_on(async {
        for attributes in [["author", "editor"], ["author", "title"]] {
            let (_, db) = library().await;
            db.create_relationship("books", Relationship::many_to_one("authors").key("author")).await.unwrap();
            db.create_relationship("books", Relationship::many_to_one("authors").key("editor").two_way_key("edited"))
                .await
                .unwrap();
            db.create_index("books", Index::unique("pair", attributes, Vec::new(), Vec::new()).unwrap()).await.unwrap();
            seed_authors(&db).await;

            for (id, title, author, editor) in [
                ("notes", "Notes", "ada", "grace"),
                ("letters", "Letters", "ada", "ada"),
                ("essays", "Notes", "grace", "grace"),
            ] {
                let book = doc(&[(document::ID, id), ("title", title), ("author", author), ("editor", editor)]);
                db.create_document("books", book).await.unwrap();
            }

            let copy = doc(&[(document::ID, "copy"), ("title", "Notes"), ("author", "ada"), ("editor", "grace")]);
            let error = db.create_document("books", copy).await.unwrap_err();
            assert!(error.is_a(Kind::Duplicate), "{attributes:?}: the refusal is a duplicate, got {error:?}");
        }
    });
}

#[test]
fn an_index_on_a_relationship_without_a_column_is_refused() {
    let related =
        |key: &str| format!("Cannot index relationship \"{key}\": its value is stored on the related collection.");
    let junction =
        |key: &str| format!("Cannot index relationship \"{key}\": its value is stored in a junction collection.");
    let key =
        |key: &str, attributes: &[&str]| Index::key(key, attributes.iter().copied(), Vec::new(), Vec::new()).unwrap();
    let unique = |key: &str, attributes: &[&str]| {
        Index::unique(key, attributes.iter().copied(), Vec::new(), Vec::new()).unwrap()
    };
    let cases = [
        ("the child of a one-way relationship", "authors", key("by_books", &["books"]), related("books")),
        (
            "a unique over the child of a one-way relationship",
            "authors",
            unique("name_books", &["name", "books"]),
            related("books"),
        ),
        ("the parent of a many-to-many", "books", key("by_editors", &["editors"]), junction("editors")),
        (
            "a unique over the child of a many-to-many",
            "authors",
            unique("edited_name", &["edited", "name"]),
            junction("edited"),
        ),
    ];
    block_on(async {
        for (case, collection, index, message) in cases {
            let (_, db) = library().await;
            db.create_relationship("books", Relationship::many_to_one("authors").key("author").two_way_key("books"))
                .await
                .unwrap();
            db.create_relationship(
                "books",
                Relationship::many_to_many("authors").two_way(true).key("editors").two_way_key("edited"),
            )
            .await
            .unwrap();
            let books = index_keys(&db, "books").await;
            let authors = index_keys(&db, "authors").await;

            let error = db.create_index(collection, index).await.unwrap_err();
            assert_eq!((error.kind(), error.message()), (Kind::Index, message.as_str()), "{case}");

            assert_eq!(index_keys(&db, "books").await, books, "{case}");
            assert_eq!(index_keys(&db, "authors").await, authors, "{case}");
        }

        let (_, db) = library().await;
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
            vec![key("by_writers", &["label", "writers"])],
            None,
            true,
            Array::new(),
        )
        .unwrap();
        let error = db.create_collection(shelves).await.unwrap_err();
        assert_eq!((error.kind(), error.message()), (Kind::Index, junction("writers").as_str()), "a new collection");
        assert!(
            db.silent(db.find_collection("shelves")).await.unwrap().is_none(),
            "a refused collection is not created"
        );
    });
}

async fn junction(db: &Database, collection: &str) -> String {
    let sequence = db.get_collection(collection).await.unwrap().sequence().map(crate::value::to_text).unwrap();
    format!("_{sequence}_{sequence}")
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
            let junction = junction(&db, "books").await;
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
