//! Ported from utopia-php/database 10.5.1 `tests/unit/MongoAdapterPathsTest.php`,
//! against the recording driver of `mongo_probe` as PHP's tests run against
//! a stand-in `Utopia\Mongo\Client`.
//!
//! Ported: `testManyToManyKeysAreRenamedInTheJunctionOfEitherSide`,
//! `testSharedIndexesAreTheKeysListedByDefinitionsTheOwnerDoesNotOwnAcrossBatches`
//! and the rows of
//! `testRenamingARelationshipKeyRebuildsTheUserIndexesOnTheNewField`.

#![cfg(feature = "mongo")]

mod mongo_probe;

use mongo_probe::{Call, Fake, NAMESPACE, adapter, batch};
use php_std::json::{self, Flags};
use utopia_database::Adapter;
use utopia_database::adapter::Relationships;
use utopia_database::attribute::Attribute;
use utopia_database::relationship::{Relationship, RelationshipSide, Update};
use utopia_database::value::Value;
use utopia_database::{Document, Index};
use utopia_mongo::bson::{Document as BsonDocument, doc};

/// A write the adapter sent: `update` with its updates, `dropIndexes` with
/// the names, `createIndexes` with the name, key fields and uniqueness of
/// the index created.
#[derive(Debug, PartialEq)]
enum Write {
    Update(String, BsonDocument),
    DropIndexes(String, Vec<String>),
    CreateIndexes(String, String, Vec<String>, bool),
}

fn writes(calls: Vec<Call>) -> Vec<Write> {
    calls
        .into_iter()
        .filter_map(|call| match call {
            Call::Update { collection, updates, .. } => Some(Write::Update(collection, updates)),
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
    let name = format!("{NAMESPACE}_{collection}");
    vec![
        Write::Update(name.clone(), doc! { "$rename": rename }),
        Write::DropIndexes(name.clone(), vec![index.to_owned()]),
        Write::CreateIndexes(
            name,
            index.to_owned(),
            attributes.iter().map(|attribute| (*attribute).to_owned()).collect(),
            true,
        ),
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
