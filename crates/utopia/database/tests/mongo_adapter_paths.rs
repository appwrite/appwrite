//! Ported from utopia-php/database 10.5.1 `tests/unit/MongoAdapterPathsTest.php`,
//! against the recording driver of `mongo_probe` as PHP's tests run against
//! a stand-in `Utopia\Mongo\Client`.
//!
//! Ported: `testManyToManyKeysAreRenamedInTheJunctionOfEitherSide`,
//! `testSharedIndexesAreTheKeysListedByDefinitionsTheOwnerDoesNotOwnAcrossBatches`,
//! the rows of
//! `testRenamingARelationshipKeyRebuildsTheUserIndexesOnTheNewField`,
//! `testAFailedIndexRebuildRestoresTheIndexesAndRenamesTheFieldsBack`,
//! `testAFailedRestoreIsReportedAsAnIncompleteRollback`,
//! `testAFailedJunctionRenameRenamesEachFieldBack`,
//! `testARelationshipRenameUnderSharedTablesMovesOnlyTheOwnersDocumentsAndKeepsTheIndexAnotherTenantLists`,
//! `testASharedTablesRenameWhoseRebuildFailsRestoresOnlyWhatItRebuilt`,
//! `testARelationshipRenameOfADefinitionWithoutATenantStaysUnscoped`,
//! `testASharedTablesRenameFailsBeforeAnyWriteWhenTheTenantHasNoDefinition`,
//! `testASharedTablesRenamePrefersTheTenantsOwnDefinitionWhicheverRowComesFirst`,
//! `testReversingARenameAfterTheMetadataWasRestoredRecreatesTheIndexTheEngineHeld`,
//! `testAFailedSharedIndexLookupAfterTheRenameRenamesTheFieldsBack`,
//! `testARelatedCollectionRenameUnderSharedTablesIsScopedToItsOwnDefinitionsTenant`,
//! `testASelfRelationshipWhoseKeysBothChangeRenamesEachFieldBack`,
//! `testAFailureInTheSecondCollectionIsUndoneBeforeTheFirst` and
//! `testAFailedDropDuringTheRollbackSkipsItsCreateAndIsReportedIncomplete`.
//!
//! PHP's `assertSame` compares filters by key order and type, so filters
//! and specifications are compared as [`Ordered`] documents: by their keys
//! in order and their values with BSON integer widths.

#![cfg(feature = "mongo")]

mod mongo_probe;

use std::fmt;

use mongo_probe::{Call, Fake, NAMESPACE, adapter, batch, fail_on_call};
use php_std::json::{self, Flags};
use utopia_database::adapter::Relationships;
use utopia_database::adapter::mongo::from_client;
use utopia_database::attribute::Attribute;
use utopia_database::error::{Error, Kind};
use utopia_database::relationship::{Relationship, RelationshipSide, Update};
use utopia_database::value::Value;
use utopia_database::{Adapter, Document, Index};
use utopia_mongo::bson::{Bson, Document as BsonDocument, doc};

/// A BSON document compared as PHP's `assertSame` compares arrays: by its
/// keys in order and its values with their types, integer widths included.
struct Ordered(BsonDocument);

impl PartialEq for Ordered {
    fn eq(&self, other: &Self) -> bool {
        same_document(&self.0, &other.0)
    }
}

/// Whether two documents hold the same keys in the same order, each with
/// the [`same_value`].
fn same_document(left: &BsonDocument, right: &BsonDocument) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|((left_key, left_value), (right_key, right_value))| {
            left_key == right_key && same_value(left_value, right_value)
        })
}

/// Whether two values are the same: documents and arrays element by
/// element in order, scalars by their BSON type and value.
fn same_value(left: &Bson, right: &Bson) -> bool {
    match (left, right) {
        (Bson::Document(left), Bson::Document(right)) => same_document(left, right),
        (Bson::Array(left), Bson::Array(right)) => {
            left.len() == right.len() && left.iter().zip(right).all(|(left, right)| same_value(left, right))
        }
        _ => left.element_type() == right.element_type() && left == right,
    }
}

impl fmt::Debug for Ordered {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, formatter)
    }
}

/// A write the adapter sent: `update` with its filter and updates,
/// `dropIndexes` with the names, `createIndexes` with the name, key fields
/// and uniqueness of the index created (`summarise()`).
#[derive(Debug, PartialEq)]
enum Write {
    Update(String, Ordered, Ordered),
    DropIndexes(String, Vec<String>),
    CreateIndexes(String, String, Vec<String>, bool),
}

/// The calls that write, in order (`writes()`).
fn write_calls(calls: Vec<Call>) -> Vec<Call> {
    calls
        .into_iter()
        .filter(|call| matches!(call, Call::Update { .. } | Call::DropIndexes { .. } | Call::CreateIndexes { .. }))
        .collect()
}

fn writes(calls: Vec<Call>) -> Vec<Write> {
    write_calls(calls)
        .into_iter()
        .filter_map(|call| match call {
            Call::Update { collection, filter, updates } => {
                Some(Write::Update(collection, Ordered(filter), Ordered(updates)))
            }
            Call::DropIndexes { collection, indexes, .. } => Some(Write::DropIndexes(collection, indexes)),
            Call::CreateIndexes { collection, indexes, .. } => {
                let created = indexes.first().cloned().unwrap_or_default();
                Some(Write::CreateIndexes(
                    collection,
                    created.get_str("name").unwrap_or_default().to_owned(),
                    created.get_document("key").map(|key| key.keys().cloned().collect()).unwrap_or_default(),
                    created.get_bool("unique").unwrap_or(false),
                ))
            }
            _ => None,
        })
        .collect()
}

/// The writes of one rename: the fields renamed, then the index dropped
/// and created again over `attributes`.
fn rebuilt(collection: &str, rename: BsonDocument, index: &str, attributes: &[&str]) -> Vec<Write> {
    let name = collection_name(collection);
    vec![
        update(&name, doc! {}, doc! { "$rename": rename }),
        index_drop(&name, index),
        index_build(&name, index, attributes, true),
    ]
}

fn encoded(documents: Vec<Document>) -> String {
    let list = Value::Array(documents.iter().map(|document| Value::Array(document.array_copy())).collect());
    json::encode(&list, Flags::NONE, json::DEFAULT_DEPTH).expect("definitions encode")
}

fn key_index(key: &str, attributes: &[&str]) -> Index {
    Index::key(key, attributes.iter().copied(), vec![], vec![]).unwrap()
}

fn unique(key: &str, attributes: &[&str]) -> Index {
    Index::unique(key, attributes.iter().copied(), vec![], vec![]).unwrap()
}

fn rename_key(key: &str) -> Update {
    Update { key: Some(key.to_owned()), ..Update::default() }
}

fn author() -> Relationship {
    Relationship::many_to_one("authors").key("author").two_way_key("books")
}

/// The writes `update_relationship` sends for a collection whose metadata
/// holds `attributes` and `indexes`.
async fn rename_writes(
    collection: &str,
    relationship: Relationship,
    update: Update,
    attributes: Vec<Attribute>,
    indexes: Vec<Index>,
) -> Vec<Write> {
    let fake = Fake::new();
    let row = doc! {
        "_uid": collection,
        "indexes": encoded(indexes.iter().map(Index::to_document).collect()),
        "attributes": encoded(attributes.iter().map(|attribute| attribute.to_document().unwrap()).collect()),
    };
    fake.on_find(move |_, _| Ok(batch(vec![row.clone()])));
    let names: Vec<String> = indexes.iter().map(|index| index.key.clone()).collect();
    fake.with_ready_indexes(&names.iter().map(String::as_str).collect::<Vec<_>>());
    let adapter = adapter(fake.clone()).await;

    adapter.update_relationship(collection, &relationship, RelationshipSide::Parent, &update).await.unwrap();

    writes(fake.calls())
}

#[utopia_async::test]
async fn test_many_to_many_keys_are_renamed_in_the_junction_of_either_side() {
    let fake = Fake::new();
    fake.on_find(|_, filter| {
        Ok(batch(match filter.get_str("_uid") {
            Ok("books") => vec![doc! { "_uid": "books", "_id": "11" }],
            Ok("authors") => vec![doc! { "_uid": "authors", "_id": "22" }],
            _ => vec![],
        }))
    });
    let adapter = adapter(fake.clone()).await;

    let books = Relationship::many_to_many("authors").two_way(true).key("authors").two_way_key("books");
    adapter.update_relationship("books", &books, RelationshipSide::Parent, &rename_key("writers")).await.unwrap();
    let authors = Relationship::many_to_many("books").two_way(true).key("books").two_way_key("authors");
    adapter.update_relationship("authors", &authors, RelationshipSide::Child, &rename_key("titles")).await.unwrap();

    let junction = format!("{NAMESPACE}__11_22");
    assert_eq!(
        fake.updates(),
        vec![
            (junction.clone(), doc! { "$rename": { "authors": "writers" } }),
            (junction, doc! { "$rename": { "books": "titles" } }),
        ]
    );
}

#[utopia_async::test]
async fn test_many_to_many_without_a_rename_reads_and_writes_nothing() {
    let fake = Fake::new();
    let adapter = adapter(fake.clone()).await;

    let books = Relationship::many_to_many("authors").two_way(true).key("authors").two_way_key("books");
    assert!(
        adapter.update_relationship("books", &books, RelationshipSide::Parent, &rename_key("authors")).await.unwrap()
    );

    assert!(fake.calls().iter().all(|call| matches!(call, Call::Connect)));
}

#[utopia_async::test]
async fn test_renaming_the_key_of_this_collection_rebuilds_its_user_index_on_the_new_field() {
    let writes = rename_writes(
        "books",
        author(),
        rename_key("writer"),
        vec![
            Attribute::string("title", 64),
            Attribute::relationship("author", author(), RelationshipSide::Parent).unwrap(),
        ],
        vec![
            key_index("_index_author", &["author"]),
            key_index("by_title", &["title"]),
            unique("unique_author_title", &["author", "title"]),
        ],
    )
    .await;

    assert_eq!(writes, rebuilt("books", doc! { "author": "writer" }, "unique_author_title", &["writer", "title"]));
}

#[utopia_async::test]
async fn test_a_key_renamed_back_once_the_metadata_names_it_again_rebuilds_its_user_index() {
    let writes = rename_writes(
        "books",
        Relationship::many_to_one("authors").key("writer").two_way_key("books"),
        rename_key("author"),
        vec![
            Attribute::string("title", 64),
            Attribute::relationship("author", author(), RelationshipSide::Parent).unwrap(),
        ],
        vec![
            key_index("_index_author", &["author"]),
            key_index("by_title", &["title"]),
            unique("unique_author_title", &["author", "title"]),
        ],
    )
    .await;

    assert_eq!(writes, rebuilt("books", doc! { "writer": "author" }, "unique_author_title", &["author", "title"]));
}

#[utopia_async::test]
async fn test_renaming_the_two_way_key_of_the_related_collection_rebuilds_its_user_index() {
    let books = Relationship::one_to_many("books").two_way(true).key("books").two_way_key("author");
    let writes = rename_writes(
        "authors",
        books.clone(),
        Update { two_way_key: Some("writer".to_owned()), ..Update::default() },
        vec![
            Attribute::string("title", 64),
            Attribute::relationship("author", books.inverse("authors"), RelationshipSide::Child).unwrap(),
        ],
        vec![key_index("_index_author", &["author"]), unique("unique_author_title", &["author", "title"])],
    )
    .await;

    assert_eq!(writes, rebuilt("books", doc! { "author": "writer" }, "unique_author_title", &["writer", "title"]));
}

#[utopia_async::test]
async fn test_renaming_both_keys_of_a_self_relationship_rebuilds_their_index_once() {
    let mentor = Relationship::one_to_one("people").key("mentor").two_way(true).two_way_key("mentee");
    let writes = rename_writes(
        "people",
        mentor.clone(),
        Update { key: Some("guide".to_owned()), two_way_key: Some("pupil".to_owned()), ..Update::default() },
        vec![
            Attribute::relationship("mentor", mentor.clone(), RelationshipSide::Parent).unwrap(),
            Attribute::relationship("mentee", mentor.inverse("people"), RelationshipSide::Child).unwrap(),
        ],
        vec![
            key_index("_index_mentor", &["mentor"]),
            key_index("_index_mentee", &["mentee"]),
            unique("unique_pair", &["mentor", "mentee"]),
        ],
    )
    .await;

    assert_eq!(
        writes,
        rebuilt("people", doc! { "mentor": "guide", "mentee": "pupil" }, "unique_pair", &["guide", "pupil"])
    );
}

#[utopia_async::test]
async fn test_a_dotted_object_path_beside_the_renamed_key_is_rebuilt_as_an_object_path() {
    let writes = rename_writes(
        "books",
        author(),
        rename_key("writer"),
        vec![Attribute::object("meta"), Attribute::relationship("author", author(), RelationshipSide::Parent).unwrap()],
        vec![key_index("_index_author", &["author"]), unique("unique_author_colour", &["author", "meta.colour"])],
    )
    .await;

    assert_eq!(
        writes,
        rebuilt("books", doc! { "author": "writer" }, "unique_author_colour", &["writer", "meta.colour"])
    );
}

#[utopia_async::test]
async fn test_a_user_index_whose_key_has_the_relationship_prefix_is_rebuilt() {
    let writes = rename_writes(
        "books",
        author(),
        rename_key("writer"),
        vec![
            Attribute::string("title", 64),
            Attribute::relationship("author", author(), RelationshipSide::Parent).unwrap(),
        ],
        vec![key_index("_index_author", &["author"]), unique("_index_custom", &["author", "title"])],
    )
    .await;

    assert_eq!(writes, rebuilt("books", doc! { "author": "writer" }, "_index_custom", &["writer", "title"]));
}

#[utopia_async::test]
async fn test_shared_indexes_are_the_keys_listed_by_definitions_the_owner_does_not_own_across_batches() {
    let fake = Fake::new();
    fake.on_find(|_, _| {
        Ok(doc! { "cursor": {
            "firstBatch": [{ "indexes": r#"[{"$id":"By_Title"},{"$id":"unique_isbn"}]"# }],
            "id": 7_i64,
        } })
    });
    fake.on_get_more(|_, _, _| {
        Ok(doc! { "cursor": { "nextBatch": [{ "indexes": r#"[{"$id":"by_year"}]"# }, {}], "id": 0_i64 } })
    });
    let adapter = adapter(fake.clone()).await;

    assert!(
        adapter.shared_indexes("books", &Value::Int(1)).await.unwrap().is_empty(),
        "Without shared tables no other tenant shares an index"
    );
    assert!(fake.calls().iter().all(|call| matches!(call, Call::Connect)));

    adapter.set_shared_tables(true);
    adapter.set_tenant(Value::Int(1));

    assert_eq!(adapter.shared_indexes("books", &Value::Int(2)).await.unwrap(), ["by_title", "unique_isbn", "by_year"]);
    let reads: Vec<(String, BsonDocument)> = fake
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::Find { collection, filter, .. } => Some((collection, filter)),
            _ => None,
        })
        .collect();
    assert_eq!(reads, [(format!("{NAMESPACE}__metadata"), doc! { "_uid": "books", "_tenant": { "$ne": 2 } })]);
    let cursors: Vec<i64> = fake
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::GetMore { cursor, .. } => Some(cursor),
            _ => None,
        })
        .collect();
    assert_eq!(cursors, [7]);
}

fn collection_name(collection: &str) -> String {
    format!("{NAMESPACE}_{collection}")
}

fn books() -> String {
    collection_name("books")
}

fn update(collection: &str, filter: BsonDocument, updates: BsonDocument) -> Write {
    Write::Update(collection.to_owned(), Ordered(filter), Ordered(updates))
}

fn index_drop(collection: &str, index: &str) -> Write {
    Write::DropIndexes(collection.to_owned(), vec![index.to_owned()])
}

fn index_build(collection: &str, index: &str, keys: &[&str], unique: bool) -> Write {
    Write::CreateIndexes(
        collection.to_owned(),
        index.to_owned(),
        keys.iter().map(|key| (*key).to_owned()).collect(),
        unique,
    )
}

/// The filter of every `find` so far.
fn find_filters(fake: &Fake) -> Vec<Ordered> {
    fake.calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::Find { filter, .. } => Some(Ordered(filter)),
            _ => None,
        })
        .collect()
}

/// `isSharedIndexLookup($arguments)`: a read of the definitions held by a
/// tenant other than one.
fn is_shared_index_lookup(filter: &BsonDocument) -> bool {
    filter.get_document("_tenant").is_ok_and(|tenant| tenant.contains_key("$ne"))
}

/// `definition($collection, $attributes, $indexes, $tenant)`: a metadata
/// row as the engine stores it.
fn definition(collection: &str, attributes: Vec<Attribute>, indexes: Vec<Index>, tenant: Option<i32>) -> BsonDocument {
    let mut row = doc! {
        "_uid": collection,
        "indexes": encoded(indexes.iter().map(Index::to_document).collect()),
        "attributes": encoded(attributes.iter().map(|attribute| attribute.to_document().unwrap()).collect()),
    };
    if let Some(tenant) = tenant {
        row.insert("_tenant", tenant);
    }
    row
}

/// `booksIndexes()`.
fn books_indexes() -> Vec<Index> {
    vec![
        key_index("_index_author", &["author"]),
        unique("unique_author_title", &["author", "title"]),
        key_index("by_author_year", &["author", "year"]),
    ]
}

/// `booksDefinition($tenant)`: the books definition with a relationship
/// `author` its user indexes cover.
fn books_definition(tenant: Option<i32>) -> BsonDocument {
    definition(
        "books",
        vec![
            Attribute::string("title", 64),
            Attribute::integer("year"),
            Attribute::relationship("author", author(), RelationshipSide::Parent).unwrap(),
        ],
        books_indexes(),
        tenant,
    )
}

/// `replyReady($indexes)`.
fn reply_ready(fake: &Fake, indexes: &[Index]) {
    let names: Vec<&str> = indexes.iter().map(|index| index.key.as_str()).collect();
    fake.with_ready_indexes(&names);
}

/// `replyWithBooks($tenant, $shared)`: the books definition of `tenant`,
/// and the definitions of other tenants listing the `shared` index keys.
fn reply_with_books(fake: &Fake, tenant: Option<i32>, shared: &[&str]) {
    let listed = shared.iter().map(|key| format!(r#"{{"$id":"{key}"}}"#)).collect::<Vec<_>>().join(",");
    let others = if shared.is_empty() { vec![] } else { vec![doc! { "indexes": format!("[{listed}]") }] };
    fake.on_find(move |_, filter| {
        Ok(batch(if is_shared_index_lookup(filter) { others.clone() } else { vec![books_definition(tenant)] }))
    });
    reply_ready(fake, &books_indexes());
}

/// `renameAuthor($adapter)`.
async fn rename_author(adapter: &utopia_database::adapter::mongo::Mongo) -> utopia_database::Result<bool> {
    adapter.update_relationship("books", &author(), RelationshipSide::Parent, &rename_key("writer")).await
}

/// The first index specification of the write at `position`, a build.
fn specification(fake: &Fake, position: usize) -> BsonDocument {
    match write_calls(fake.calls()).into_iter().nth(position) {
        Some(Call::CreateIndexes { indexes, .. }) => indexes.into_iter().next().unwrap_or_default(),
        _ => BsonDocument::new(),
    }
}

/// `renamedSpecification($specification, $from, $to)`: the specification
/// with the field renamed in its key and partial filter, in place.
fn renamed_specification(specification: &BsonDocument, from: &str, to: &str) -> BsonDocument {
    let mut renamed = specification.clone();
    for part in ["key", "partialFilterExpression"] {
        let Ok(fields) = specification.get_document(part) else { continue };
        let mut moved = BsonDocument::new();
        for (field, value) in fields {
            moved.insert(if field == from { to } else { field.as_str() }, value.clone());
        }
        renamed.insert(part, moved);
    }
    renamed
}

/// `partialFilterType($specification, $field)`.
fn partial_filter_type(specification: &BsonDocument, field: &str) -> Option<Bson> {
    specification.get_document("partialFilterExpression").ok()?.get_document(field).ok()?.get("$type").cloned()
}

/// Asserts `error` is the client failure the driver raised, as it is.
fn assert_unchanged(error: &Error, injected: utopia_mongo::Error, message: &str) {
    let expected = from_client(injected);
    assert_eq!(
        (error.kind(), error.message(), error.code()),
        (expected.kind(), expected.message(), expected.code()),
        "{message}"
    );
}

/// Asserts `error` reports an incomplete rollback of `cause`.
fn assert_incomplete(error: &Error, message: &str, cause: utopia_mongo::Error) {
    assert_eq!(error.kind(), Kind::Database);
    assert_eq!(error.message(), message);
    let previous = error.previous().expect("the rollback failure keeps the error as its previous");
    assert_unchanged(previous, cause, "The previous is the error that failed the update");
}

fn build_failure() -> utopia_mongo::Error {
    utopia_mongo::Error::exception("the index build failed", 67)
}

#[utopia_async::test]
async fn test_a_failed_index_rebuild_restores_the_indexes_and_renames_the_fields_back() {
    let fake = Fake::new();
    reply_with_books(&fake, None, &[]);
    let builds = fail_on_call(2, build_failure());
    fake.on_create_indexes(move |_, _| builds.answer(true));
    let drops = fail_on_call(3, utopia_mongo::Error::exception("index not found with name [by_author_year]", 27));
    fake.on_drop_indexes(move |_, _| drops.answer(()));
    let adapter = adapter(fake.clone()).await;

    let error = rename_author(&adapter).await.expect_err("A failed index rebuild must fail the relationship update");

    assert_unchanged(&error, build_failure(), "With every rollback step done the original error is returned unchanged");
    let books = books();
    assert_eq!(
        writes(fake.calls()),
        vec![
            update(&books, doc! {}, doc! { "$rename": { "author": "writer" } }),
            index_drop(&books, "unique_author_title"),
            index_build(&books, "unique_author_title", &["writer", "title"], true),
            index_drop(&books, "by_author_year"),
            index_build(&books, "by_author_year", &["writer", "year"], false),
            index_drop(&books, "by_author_year"),
            index_build(&books, "by_author_year", &["author", "year"], false),
            index_drop(&books, "unique_author_title"),
            index_build(&books, "unique_author_title", &["author", "title"], true),
            update(
                &books,
                doc! { "writer": { "$exists": true }, "author": { "$exists": false } },
                doc! { "$rename": { "writer": "author" } },
            ),
        ],
        "The rebuilt indexes are put back in reverse, tolerating one the failure left missing, then the field is renamed back"
    );
    let rebuilt_unique = specification(&fake, 2);
    let failed_key = specification(&fake, 4);
    let restored_key = specification(&fake, 6);
    let restored_unique = specification(&fake, 8);
    assert_eq!(
        Ordered(restored_key),
        Ordered(renamed_specification(&failed_key, "writer", "author")),
        "The index whose rebuild failed is recreated as it was"
    );
    assert_eq!(
        Ordered(restored_unique.clone()),
        Ordered(renamed_specification(&rebuilt_unique, "writer", "author")),
        "The rebuilt index is recreated as it was"
    );
    assert_eq!(
        partial_filter_type(&restored_unique, "author"),
        Some(Bson::String("string".to_owned())),
        "The recreated index types its fields by the original attribute names"
    );
}

#[utopia_async::test]
async fn test_a_failed_restore_is_reported_as_an_incomplete_rollback() {
    let fake = Fake::new();
    reply_with_books(&fake, None, &[]);
    let builds = fail_on_call(2, build_failure());
    fake.on_create_indexes(move |_, _| builds.answer(true));
    let updates = fail_on_call(2, utopia_mongo::Error::exception("the rename back failed", 1));
    fake.on_update(move |_, _, _| updates.answer(1));
    let adapter = adapter(fake.clone()).await;

    let error = rename_author(&adapter).await.expect_err("A failed index rebuild must fail the relationship update");

    assert_incomplete(
        &error,
        "Failed to restore the fields and indexes of 'books' (rollback incomplete): the rename back failed | Cause: the index build failed",
        build_failure(),
    );
    let books = books();
    assert_eq!(
        writes(fake.calls()).split_off(5),
        vec![
            index_drop(&books, "by_author_year"),
            index_build(&books, "by_author_year", &["author", "year"], false),
            index_drop(&books, "unique_author_title"),
            index_build(&books, "unique_author_title", &["author", "title"], true),
            update(
                &books,
                doc! { "writer": { "$exists": true }, "author": { "$exists": false } },
                doc! { "$rename": { "writer": "author" } },
            ),
        ],
        "Every rollback step runs although one fails"
    );
}

#[utopia_async::test]
async fn test_a_failed_junction_rename_renames_each_field_back() {
    let failure = || utopia_mongo::Error::exception("the junction rename failed", 1);
    let fake = Fake::new();
    fake.on_find(|_, filter| {
        Ok(batch(match filter.get_str("_uid") {
            Ok("books") => vec![doc! { "_uid": "books", "_id": "11" }],
            Ok("authors") => vec![doc! { "_uid": "authors", "_id": "22" }],
            _ => vec![],
        }))
    });
    let updates = fail_on_call(1, failure());
    fake.on_update(move |_, _, _| updates.answer(1));
    let adapter = adapter(fake.clone()).await;

    let relationship = Relationship::many_to_many("authors").two_way(true).key("authors").two_way_key("books");
    let error = adapter
        .update_relationship(
            "books",
            &relationship,
            RelationshipSide::Parent,
            &Update { key: Some("writers".to_owned()), two_way_key: Some("titles".to_owned()), ..Update::default() },
        )
        .await
        .expect_err("A failed junction rename must fail the relationship update");

    assert_unchanged(&error, failure(), "With every rollback step done the original error is returned unchanged");
    let junction = collection_name("_11_22");
    assert_eq!(
        writes(fake.calls()),
        vec![
            update(&junction, doc! {}, doc! { "$rename": { "authors": "writers", "books": "titles" } }),
            update(
                &junction,
                doc! { "writers": { "$exists": true }, "authors": { "$exists": false } },
                doc! { "$rename": { "writers": "authors" } },
            ),
            update(
                &junction,
                doc! { "titles": { "$exists": true }, "books": { "$exists": false } },
                doc! { "$rename": { "titles": "books" } },
            ),
        ],
        "A rename that may have applied in part is reversed field by field, only where the old field is absent"
    );
}

#[utopia_async::test]
async fn test_a_relationship_rename_under_shared_tables_moves_only_the_owners_documents_and_keeps_the_index_another_tenant_lists()
 {
    let fake = Fake::new();
    reply_with_books(&fake, Some(1), &["Unique_Author_Title"]);
    let adapter = adapter(fake.clone()).await;
    adapter.set_shared_tables(true);
    adapter.set_tenant(Value::Int(1));

    rename_author(&adapter).await.unwrap();

    assert!(find_filters(&fake).contains(&Ordered(doc! { "_uid": "books", "_tenant": { "$ne": 1 } })));
    let books = books();
    assert_eq!(
        writes(fake.calls()),
        vec![
            update(&books, doc! { "_tenant": 1 }, doc! { "$rename": { "author": "writer" } }),
            index_drop(&books, "by_author_year"),
            index_build(&books, "by_author_year", &["_tenant", "writer", "year"], false),
        ],
        "Only the owner's documents move, and the index another tenant's definition lists stays on the old field"
    );
}

#[utopia_async::test]
async fn test_a_shared_tables_rename_whose_rebuild_fails_restores_only_what_it_rebuilt() {
    let fake = Fake::new();
    reply_with_books(&fake, Some(1), &["Unique_Author_Title"]);
    let builds = fail_on_call(1, build_failure());
    fake.on_create_indexes(move |_, _| builds.answer(true));
    let adapter = adapter(fake.clone()).await;
    adapter.set_shared_tables(true);
    adapter.set_tenant(Value::Int(1));

    let error = rename_author(&adapter).await.expect_err("A failed index rebuild must fail the relationship update");

    assert_unchanged(&error, build_failure(), "With every rollback step done the original error is returned unchanged");
    let books = books();
    assert_eq!(
        writes(fake.calls()),
        vec![
            update(&books, doc! { "_tenant": 1 }, doc! { "$rename": { "author": "writer" } }),
            index_drop(&books, "by_author_year"),
            index_build(&books, "by_author_year", &["_tenant", "writer", "year"], false),
            index_drop(&books, "by_author_year"),
            index_build(&books, "by_author_year", &["_tenant", "author", "year"], false),
            update(
                &books,
                doc! { "writer": { "$exists": true }, "author": { "$exists": false }, "_tenant": 1 },
                doc! { "$rename": { "writer": "author" } },
            ),
        ],
        "The rollback restores only the owner's documents and the index it rebuilt"
    );
}

#[utopia_async::test]
async fn test_a_relationship_rename_of_a_definition_without_a_tenant_stays_unscoped() {
    let fake = Fake::new();
    reply_with_books(&fake, None, &[]);
    let adapter = adapter(fake.clone()).await;
    adapter.set_shared_tables(true);
    adapter.set_tenant(Value::Int(1));

    rename_author(&adapter).await.unwrap();

    assert_eq!(
        writes(fake.calls()).into_iter().next(),
        Some(update(&books(), doc! {}, doc! { "$rename": { "author": "writer" } })),
        "A definition without a tenant is every tenant's, so the rename moves every document"
    );
    assert!(
        find_filters(&fake).contains(&Ordered(doc! { "_uid": "books", "_tenant": { "$ne": Bson::Null } })),
        "The indexes kept are those of every tenant's own definition"
    );
}

#[utopia_async::test]
async fn test_a_shared_tables_rename_fails_before_any_write_when_the_tenant_has_no_definition() {
    let fake = Fake::new();
    fake.on_find(|_, _| Ok(batch(vec![])));
    let adapter = adapter(fake.clone()).await;
    adapter.set_shared_tables(true);
    adapter.set_tenant(Value::Int(1));

    let error = rename_author(&adapter).await.expect_err("A rename whose definition cannot be read must fail");

    assert_eq!((error.kind(), error.message()), (Kind::Database, "Collection not found"));
    assert_eq!(
        writes(fake.calls()),
        vec![],
        "A missing definition must not widen the rename to every tenant's documents"
    );
    assert_eq!(find_filters(&fake), vec![Ordered(doc! { "_uid": "books", "_tenant": { "$in": [1, Bson::Null] } })]);
}

#[utopia_async::test]
async fn test_a_shared_tables_rename_prefers_the_tenants_own_definition_whichever_row_comes_first() {
    let fake = Fake::new();
    fake.on_find(|_, filter| {
        Ok(batch(if is_shared_index_lookup(filter) {
            vec![]
        } else {
            vec![books_definition(None), books_definition(Some(1))]
        }))
    });
    reply_ready(&fake, &books_indexes());
    let adapter = adapter(fake.clone()).await;
    adapter.set_shared_tables(true);
    adapter.set_tenant(Value::Int(1));

    rename_author(&adapter).await.unwrap();

    assert_eq!(
        find_filters(&fake),
        vec![
            Ordered(doc! { "_uid": "books", "_tenant": { "$in": [1, Bson::Null] } }),
            Ordered(doc! { "_uid": "books", "_tenant": { "$ne": 1 } }),
        ]
    );
    let books = books();
    assert_eq!(
        writes(fake.calls()),
        vec![
            update(&books, doc! { "_tenant": 1 }, doc! { "$rename": { "author": "writer" } }),
            index_drop(&books, "unique_author_title"),
            index_build(&books, "unique_author_title", &["_tenant", "writer", "title"], true),
            index_drop(&books, "by_author_year"),
            index_build(&books, "by_author_year", &["_tenant", "writer", "year"], false),
        ],
        "The tenant's own definition owns the rename although the row without a tenant comes first"
    );
}

#[utopia_async::test]
async fn test_reversing_a_rename_after_the_metadata_was_restored_recreates_the_index_the_engine_held() {
    let fake = Fake::new();
    reply_with_books(&fake, None, &[]);
    let builds = fail_on_call(1, build_failure());
    fake.on_create_indexes(move |_, _| builds.answer(true));
    let adapter = adapter(fake.clone()).await;

    let error = adapter
        .update_relationship(
            "books",
            &Relationship::many_to_one("authors").key("writer").two_way_key("books"),
            RelationshipSide::Parent,
            &rename_key("author"),
        )
        .await
        .expect_err("A failed index rebuild must fail the relationship update");

    assert_unchanged(&error, build_failure(), "With every rollback step done the original error is returned unchanged");
    let books = books();
    assert_eq!(
        writes(fake.calls()),
        vec![
            update(&books, doc! {}, doc! { "$rename": { "writer": "author" } }),
            index_drop(&books, "unique_author_title"),
            index_build(&books, "unique_author_title", &["author", "title"], true),
            index_drop(&books, "unique_author_title"),
            index_build(&books, "unique_author_title", &["writer", "title"], true),
            update(
                &books,
                doc! { "author": { "$exists": true }, "writer": { "$exists": false } },
                doc! { "$rename": { "author": "writer" } },
            ),
        ],
        "The metadata already names the target, so the index the engine held is the one on the renamed field"
    );
    assert_eq!(
        partial_filter_type(&specification(&fake, 4), "writer"),
        Some(Bson::String("string".to_owned())),
        "The recreated index types the renamed field by the attribute the metadata names"
    );
}

#[utopia_async::test]
async fn test_a_failed_shared_index_lookup_after_the_rename_renames_the_fields_back() {
    let failure = || utopia_mongo::Error::exception("the definitions could not be read", 1);
    let fake = Fake::new();
    fake.on_find(move |_, filter| {
        if is_shared_index_lookup(filter) { Err(failure()) } else { Ok(batch(vec![books_definition(Some(1))])) }
    });
    let adapter = adapter(fake.clone()).await;
    adapter.set_shared_tables(true);
    adapter.set_tenant(Value::Int(1));

    let error =
        rename_author(&adapter).await.expect_err("A failed shared index lookup must fail the relationship update");

    assert_unchanged(&error, failure(), "With every rollback step done the original error is returned unchanged");
    let books = books();
    assert_eq!(
        writes(fake.calls()),
        vec![
            update(&books, doc! { "_tenant": 1 }, doc! { "$rename": { "author": "writer" } }),
            update(
                &books,
                doc! { "writer": { "$exists": true }, "author": { "$exists": false }, "_tenant": 1 },
                doc! { "$rename": { "writer": "author" } },
            ),
        ],
        "The field renamed before the lookup failed is renamed back"
    );
}

#[utopia_async::test]
async fn test_a_related_collection_rename_under_shared_tables_is_scoped_to_its_own_definitions_tenant() {
    let fake = Fake::new();
    fake.on_find(|_, filter| {
        Ok(batch(if is_shared_index_lookup(filter) {
            vec![]
        } else if filter.get_str("_uid").is_ok_and(|id| id == "books") {
            vec![books_definition(Some(1))]
        } else {
            vec![doc! { "_uid": "authors", "indexes": "[]", "attributes": "[]" }]
        }))
    });
    reply_ready(&fake, &books_indexes());
    let adapter = adapter(fake.clone()).await;
    adapter.set_shared_tables(true);
    adapter.set_tenant(Value::Int(1));

    let relationship = Relationship::one_to_many("books").two_way(true).key("books").two_way_key("author");
    adapter
        .update_relationship(
            "authors",
            &relationship,
            RelationshipSide::Parent,
            &Update { two_way_key: Some("writer".to_owned()), ..Update::default() },
        )
        .await
        .unwrap();

    assert_eq!(
        find_filters(&fake),
        vec![
            Ordered(doc! { "_uid": "books", "_tenant": { "$in": [1, Bson::Null] } }),
            Ordered(doc! { "_uid": "books", "_tenant": { "$ne": 1 } }),
        ],
        "Only the renamed collection's definition is read, once"
    );
    let books = books();
    assert_eq!(
        writes(fake.calls()),
        vec![
            update(&books, doc! { "_tenant": 1 }, doc! { "$rename": { "author": "writer" } }),
            index_drop(&books, "unique_author_title"),
            index_build(&books, "unique_author_title", &["_tenant", "writer", "title"], true),
            index_drop(&books, "by_author_year"),
            index_build(&books, "by_author_year", &["_tenant", "writer", "year"], false),
        ],
        "The related collection's rename is scoped to the tenant of its own definition"
    );
}

#[utopia_async::test]
async fn test_a_self_relationship_whose_keys_both_change_renames_each_field_back() {
    let mentor = Relationship::one_to_one("people").key("mentor").two_way(true).two_way_key("mentee");
    let indexes = vec![
        key_index("_index_mentor", &["mentor"]),
        key_index("_index_mentee", &["mentee"]),
        unique("unique_pair", &["mentor", "mentee"]),
    ];
    let people = definition(
        "people",
        vec![
            Attribute::relationship("mentor", mentor.clone(), RelationshipSide::Parent).unwrap(),
            Attribute::relationship("mentee", mentor.inverse("people"), RelationshipSide::Child).unwrap(),
        ],
        indexes.clone(),
        Some(1),
    );
    let fake = Fake::new();
    fake.on_find(move |_, filter| {
        Ok(batch(if is_shared_index_lookup(filter) { vec![] } else { vec![people.clone()] }))
    });
    reply_ready(&fake, &indexes);
    let builds = fail_on_call(1, build_failure());
    fake.on_create_indexes(move |_, _| builds.answer(true));
    let adapter = adapter(fake.clone()).await;
    adapter.set_shared_tables(true);
    adapter.set_tenant(Value::Int(1));

    let error = adapter
        .update_relationship(
            "people",
            &mentor,
            RelationshipSide::Parent,
            &Update { key: Some("guide".to_owned()), two_way_key: Some("pupil".to_owned()), ..Update::default() },
        )
        .await
        .expect_err("A failed index rebuild must fail the relationship update");

    assert_unchanged(&error, build_failure(), "With every rollback step done the original error is returned unchanged");
    let people = collection_name("people");
    assert_eq!(
        writes(fake.calls()),
        vec![
            update(&people, doc! { "_tenant": 1 }, doc! { "$rename": { "mentor": "guide", "mentee": "pupil" } }),
            index_drop(&people, "unique_pair"),
            index_build(&people, "unique_pair", &["_tenant", "guide", "pupil"], true),
            index_drop(&people, "unique_pair"),
            index_build(&people, "unique_pair", &["_tenant", "mentor", "mentee"], true),
            update(
                &people,
                doc! { "guide": { "$exists": true }, "mentor": { "$exists": false }, "_tenant": 1 },
                doc! { "$rename": { "guide": "mentor" } },
            ),
            update(
                &people,
                doc! { "pupil": { "$exists": true }, "mentee": { "$exists": false }, "_tenant": 1 },
                doc! { "$rename": { "pupil": "mentee" } },
            ),
        ],
        "Both keys of one collection are renamed in one write and renamed back field by field"
    );
}

#[utopia_async::test]
async fn test_a_failure_in_the_second_collection_is_undone_before_the_first() {
    let book = Relationship::one_to_one("authors").key("author").two_way(true).two_way_key("book");
    let author_indexes = vec![key_index("_index_book", &["book"]), unique("unique_book_name", &["book", "name"])];
    let authors = definition(
        "authors",
        vec![
            Attribute::string("name", 64),
            Attribute::relationship("book", book.inverse("books"), RelationshipSide::Child).unwrap(),
        ],
        author_indexes.clone(),
        None,
    );
    let fake = Fake::new();
    fake.on_find(move |_, filter| {
        Ok(batch(match filter.get_str("_uid") {
            Ok("books") => vec![books_definition(None)],
            Ok("authors") => vec![authors.clone()],
            _ => vec![],
        }))
    });
    reply_ready(&fake, &[books_indexes(), author_indexes].concat());
    let builds = fail_on_call(3, build_failure());
    fake.on_create_indexes(move |_, _| builds.answer(true));
    let adapter = adapter(fake.clone()).await;

    let error = adapter
        .update_relationship(
            "books",
            &book,
            RelationshipSide::Parent,
            &Update { key: Some("writer".to_owned()), two_way_key: Some("work".to_owned()), ..Update::default() },
        )
        .await
        .expect_err("A failed index rebuild must fail the relationship update");

    assert_unchanged(&error, build_failure(), "With every rollback step done the original error is returned unchanged");
    let books = books();
    let authors = collection_name("authors");
    assert_eq!(
        writes(fake.calls()),
        vec![
            update(&books, doc! {}, doc! { "$rename": { "author": "writer" } }),
            index_drop(&books, "unique_author_title"),
            index_build(&books, "unique_author_title", &["writer", "title"], true),
            index_drop(&books, "by_author_year"),
            index_build(&books, "by_author_year", &["writer", "year"], false),
            update(&authors, doc! {}, doc! { "$rename": { "book": "work" } }),
            index_drop(&authors, "unique_book_name"),
            index_build(&authors, "unique_book_name", &["work", "name"], true),
            index_drop(&authors, "unique_book_name"),
            index_build(&authors, "unique_book_name", &["book", "name"], true),
            update(
                &authors,
                doc! { "work": { "$exists": true }, "book": { "$exists": false } },
                doc! { "$rename": { "work": "book" } },
            ),
            index_drop(&books, "by_author_year"),
            index_build(&books, "by_author_year", &["author", "year"], false),
            index_drop(&books, "unique_author_title"),
            index_build(&books, "unique_author_title", &["author", "title"], true),
            update(
                &books,
                doc! { "writer": { "$exists": true }, "author": { "$exists": false } },
                doc! { "$rename": { "writer": "author" } },
            ),
        ],
        "The undo log is walked in strict reverse, so the related collection is put back whole before this one"
    );
}

#[utopia_async::test]
async fn test_a_failed_drop_during_the_rollback_skips_its_create_and_is_reported_incomplete() {
    let fake = Fake::new();
    reply_with_books(&fake, None, &[]);
    let builds = fail_on_call(2, build_failure());
    fake.on_create_indexes(move |_, _| builds.answer(true));
    let drops = fail_on_call(3, utopia_mongo::Error::exception("not authorized to drop the index", 13));
    fake.on_drop_indexes(move |_, _| drops.answer(()));
    let adapter = adapter(fake.clone()).await;

    let error = rename_author(&adapter).await.expect_err("A failed index rebuild must fail the relationship update");

    assert_incomplete(
        &error,
        "Failed to restore the fields and indexes of 'books' (rollback incomplete): not authorized to drop the index | Cause: the index build failed",
        build_failure(),
    );
    let books = books();
    assert_eq!(
        writes(fake.calls()),
        vec![
            update(&books, doc! {}, doc! { "$rename": { "author": "writer" } }),
            index_drop(&books, "unique_author_title"),
            index_build(&books, "unique_author_title", &["writer", "title"], true),
            index_drop(&books, "by_author_year"),
            index_build(&books, "by_author_year", &["writer", "year"], false),
            index_drop(&books, "by_author_year"),
            index_drop(&books, "unique_author_title"),
            index_build(&books, "unique_author_title", &["author", "title"], true),
            update(
                &books,
                doc! { "writer": { "$exists": true }, "author": { "$exists": false } },
                doc! { "$rename": { "writer": "author" } },
            ),
        ],
        "An index whose drop fails is not created over it, and the rollback carries on"
    );
}

/// Only the requested keys reach the driver, including an explicit null.
/// Check the command even in the workspace job without database services.
#[utopia_async::test]
async fn mongo_link_update_sets_only_requested_fields() {
    use utopia_database::Collection;
    let driver = Fake::new();
    let mongo = adapter(driver.clone()).await;
    let children = Collection::create("children", "", vec![], vec![], None, true, Default::default()).unwrap();
    let requested = Document::from_pairs([("parent", Value::from("p")), ("note", Value::Null)]).unwrap();
    let mut full = requested.clone();
    full.put("$id", Value::from("c"));
    full.put("other", Value::from("old"));
    full.put("$updatedAt", Value::from("2020-01-01T00:00:00.000+00:00"));
    mongo.update_document_fields(&children, "c", full, &requested, true).await.unwrap();
    let calls = driver.updates();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].1, doc! { "$set": { "parent": "p", "note": null } });
}
