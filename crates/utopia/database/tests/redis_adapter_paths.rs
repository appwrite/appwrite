//! Ported from utopia-php/database 8.1.3 `tests/unit/Adapter/RedisAdapterPathsTest.php`,
//! against a real Redis (see `redis_probe`) instead of PHP's fake client.
//!
//! Ported at the adapter level (PHP drives some through a `Database`; the
//! adapter calls a database makes are made here directly):
//! `testNoRolesSeeNoDocumentsInADocumentSecurityCollection`,
//! `testRollbackRestoresARenamedDocument` (through `with_transaction`),
//! `testRenamingAManyToManyKeyOfATenantlessDefinition` (the definitions
//! written to `_metadata` as the database writes them), and
//! `testNullChecksAndUnsupportedMethodsOnAWholeObjectAttribute` (queries
//! typed `object` as the database types them),
//! `testRenamingAnAttributeLeavesAnObjectPathIndexWhoseFilteredNameMatches`
//! and `testARenamedRelationshipKeyKeepsItsCompositeUniqueIndex` (from
//! 10.5.0, the relationship the database records made on both sides).
//!
//! Regressions of the 10.5.0 compat runs, at the database level over the
//! index list the meta hash stores:
//! `test_deleting_an_attribute_drops_and_shrinks_its_indexes_in_the_stored_index_list`
//! (`AttributeTests::testCreateDeleteAttribute`),
//! `test_renaming_an_attribute_through_the_database_renames_it_in_the_stored_index_list`
//! (`testRenameAttribute` and `testUpdateAttributeRename`) and
//! `test_deleting_a_renamed_array_attribute_drops_its_index_from_the_stored_index_list`
//! (`testArrayAttribute`).
//!
//! Deferred until the `Database` type is ported: `testOneToManyKeyRenamedFromTheChildSide`,
//! `testManyToOneTwoWayKeyRenamedFromTheChildSide` (they read related
//! documents through the relationships hook) and
//! `testAnOperatorLimitWithAFractionIsFlooredBeforeTheWrite` (the database
//! floors the fractional limit before the adapter sees it).

#![cfg(feature = "redis")]

mod redis_probe;

use std::sync::Arc;

use redis_probe::{Content, Fault, adapter, collection, doc, namespace, s, snapshot};
use serde_json::json;
use utopia_database::adapter::redis::{KEY_PREFIX, Redis};
use utopia_database::adapter::{Find, with_transaction};
use utopia_database::attribute::{self, Attribute};
use utopia_database::relationship::{self, Relationship, RelationshipSide};
use utopia_database::value::{Array, ArrayKey, Value};
use utopia_database::{Adapter, Authorization, Collection, Database, Document, Error, Index, Kind, Query};
use utopia_query::CursorDirection;

const DATABASE: &str = "redis_paths";
const NOTES: &str = "notes";
const TENANT: i64 = 5;

async fn create_notes(adapter: &Redis<redis_probe::Probe>) {
    adapter.create_collection(NOTES, &[Attribute::string("title", 64)], &[]).await.unwrap();
}

fn ids(documents: &[Document]) -> Vec<String> {
    documents.iter().map(|d| d.id().to_owned()).collect()
}

fn unique(key: &str, attributes: &[&str]) -> Index {
    Index::unique(key, attributes.iter().copied(), vec![], vec![]).unwrap()
}

fn key_index(key: &str, attributes: &[&str]) -> Index {
    Index::key(key, attributes.iter().copied(), vec![], vec![]).unwrap()
}

#[utopia_async::test]
async fn test_unique_index_over_existing_duplicates_is_refused_by_the_adapter() {
    let probe = probe_or_skip!();
    let adapter = adapter(&probe, DATABASE, &namespace("paths_unique")).await;
    create_notes(&adapter).await;
    for id in ["first", "second"] {
        adapter
            .create_document(&collection(NOTES), doc(json!({"$id": id, "$permissions": [], "title": "same"})))
            .await
            .unwrap();
    }

    let error = adapter.create_index(NOTES, &unique("unique_title", &["title"]), &[], &[]).await.unwrap_err();
    assert_eq!(error.kind(), Kind::Unique);
    assert_eq!(error.message(), "Unique index violation");

    assert!(adapter.create_index(NOTES, &key_index("by_title", &["title"]), &[], &[]).await.unwrap());
    let error = adapter.create_index(NOTES, &key_index("by_title", &["title"]), &[], &[]).await.unwrap_err();
    assert_eq!(error.kind(), Kind::Duplicate);
    assert_eq!(error.message(), "Index already exists");

    let error = adapter.create_index("missing", &key_index("by_title", &["title"]), &[], &[]).await.unwrap_err();
    assert_eq!(error.kind(), Kind::NotFound);
    assert_eq!(error.message(), "Collection not found");
}

#[utopia_async::test]
async fn test_no_roles_see_no_documents_in_a_document_security_collection() {
    let probe = probe_or_skip!();
    let adapter = adapter(&probe, DATABASE, &namespace("paths_roles")).await;
    let authorization = Arc::new(Authorization::new(true));
    authorization.add_role("any");
    adapter.set_authorization(authorization.clone());
    create_notes(&adapter).await;

    assert!(adapter.find(&collection(NOTES), vec![], Find::default()).await.unwrap().is_empty());

    adapter
        .create_document(
            &collection(NOTES),
            doc(json!({"$id": "public", "title": "a", "$permissions": ["read(\"any\")"]})),
        )
        .await
        .unwrap();
    adapter
        .create_document(
            &collection(NOTES),
            doc(json!({"$id": "private", "title": "b", "$permissions": ["read(\"user:bob\")"]})),
        )
        .await
        .unwrap();

    assert_eq!(ids(&adapter.find(&collection(NOTES), vec![], Find::default()).await.unwrap()), ["public"]);
    let mut all = ids(&authorization.skip(adapter.find(&collection(NOTES), vec![], Find::default())).await.unwrap());
    all.sort();
    assert_eq!(all, ["private", "public"]);

    authorization.clean_roles();
    assert!(adapter.find(&collection(NOTES), vec![], Find::default()).await.unwrap().is_empty());
    assert_eq!(adapter.count(&collection(NOTES), vec![], None).await.unwrap(), 0);
}

#[utopia_async::test]
async fn test_rollback_restores_a_renamed_document() {
    let probe = probe_or_skip!();
    let adapter = adapter(&probe, DATABASE, &namespace("paths_rollback")).await;
    create_notes(&adapter).await;
    adapter
        .create_document(&collection(NOTES), doc(json!({"$id": "a", "$permissions": [], "title": "original"})))
        .await
        .unwrap();

    let result: Result<(), Error> = with_transaction(&adapter, || async {
        adapter.update_document(&collection(NOTES), "a", doc(json!({"$id": "b", "title": "renamed"})), false).await?;
        Err(Error::new(Kind::Runtime, "roll back"))
    })
    .await;
    assert_eq!(result.unwrap_err().message(), "roll back", "The transaction must rethrow");

    let a = adapter.get_document(&collection(NOTES), "a", vec![], false).await.unwrap();
    assert_eq!(a.get("title"), Some(&s("original")));
    assert!(adapter.get_document(&collection(NOTES), "b", vec![], false).await.unwrap().is_empty());
    assert!(
        adapter
            .find(&collection(NOTES), vec![Query::equal("$id", vec!["b"])], Find::default())
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(ids(&adapter.find(&collection(NOTES), vec![], Find::default()).await.unwrap()), ["a"]);
}

#[utopia_async::test]
async fn test_rollback_refuses_an_unknown_journal_entry() {
    let probe = probe_or_skip!();
    let adapter = Redis::new(probe.clone());

    adapter.start_transaction().await.unwrap();
    adapter.journal("unknown", vec![]);

    let error = adapter.rollback_transaction().await.unwrap_err();
    assert_eq!(error.kind(), Kind::Transaction);
    assert_eq!(error.message(), "Unknown journal op: unknown");
    assert!(!adapter.in_transaction(), "A failed rollback resets the depth");
}

#[utopia_async::test]
async fn test_renaming_a_many_to_many_key_of_a_tenantless_definition() {
    let probe = probe_or_skip!();
    let adapter = adapter(&probe, DATABASE, &namespace("paths_junction")).await;
    adapter.set_shared_tables(true);
    adapter.set_tenant(Value::Null);
    // The definitions the database writes without a tenant.
    adapter.create_collection("_metadata", &[], &[]).await.unwrap();
    for (id, sequence) in [("books", "1"), ("authors", "2")] {
        adapter.create_collection(id, &[Attribute::string("name", 64)], &[]).await.unwrap();
        adapter
            .create_document(
                &collection("_metadata"),
                doc(json!({"$id": id, "$sequence": sequence, "$permissions": [], "name": id})),
            )
            .await
            .unwrap();
    }
    let junction = "_1_2";
    adapter
        .create_collection(junction, &[Attribute::string("authors", 64), Attribute::string("books", 64)], &[])
        .await
        .unwrap();

    adapter.set_tenant(Value::Int(TENANT));
    adapter
        .create_document(
            &collection(junction),
            doc(json!({"$id": "link", "$permissions": [], "$tenant": TENANT, "authors": "ann", "books": "dune"})),
        )
        .await
        .unwrap();

    let relationship = Relationship::many_to_many("authors").two_way(true).key("authors").two_way_key("books");
    let update = relationship::Update { key: Some("writers".into()), ..Default::default() };
    assert!(
        adapter
            .relationships()
            .unwrap()
            .update_relationship("books", &relationship, RelationshipSide::Parent, &update)
            .await
            .unwrap()
    );

    let link = adapter.get_document(&collection(junction), "link", vec![], false).await.unwrap();
    assert_eq!(
        link.get("writers"),
        Some(&s("ann")),
        "The junction of a tenantless definition must be found from a tenant"
    );
    assert_eq!(link.get("authors"), None);
}

#[utopia_async::test]
async fn test_null_checks_and_unsupported_methods_on_a_whole_object_attribute() {
    let probe = probe_or_skip!();
    let adapter = adapter(&probe, DATABASE, &namespace("paths_object")).await;
    adapter.create_collection(NOTES, &[Attribute::object("meta")], &[]).await.unwrap();
    adapter
        .create_document(
            &collection(NOTES),
            doc(json!({"$id": "filled", "$permissions": [], "meta": {"colour": "red"}})),
        )
        .await
        .unwrap();
    adapter
        .create_document(&collection(NOTES), doc(json!({"$id": "empty", "$permissions": [], "meta": null})))
        .await
        .unwrap();
    let typed = |mut query: Query| {
        query.set_attribute_type("object");
        query
    };

    let found = adapter.find(&collection(NOTES), vec![typed(Query::is_null("meta"))], Find::default()).await.unwrap();
    assert_eq!(ids(&found), ["empty"]);
    let found =
        adapter.find(&collection(NOTES), vec![typed(Query::is_not_null("meta"))], Find::default()).await.unwrap();
    assert_eq!(ids(&found), ["filled"]);

    let error = adapter
        .find(&collection(NOTES), vec![typed(Query::less_than("meta", "x"))], Find::default())
        .await
        .unwrap_err();
    assert_eq!(error.kind(), Kind::Query);
    assert_eq!(error.message(), "Query method lessThan not supported for object attributes");
}

#[utopia_async::test]
async fn test_schema_changes_on_a_collection_without_storage() {
    let probe = probe_or_skip!();
    probe.recorder.no_memory.store(true, std::sync::atomic::Ordering::SeqCst);
    let adapter = adapter(&probe, DATABASE, &namespace("paths_missing")).await;
    probe.take_hash_writes();

    assert!(adapter.delete_index("missing", "by_title").await.unwrap());
    let relationship = Relationship::one_to_one("gone").two_way(true).key("partner").two_way_key("partnerOf");
    assert!(adapter.relationships().unwrap().create_relationship("missing", &relationship).await.unwrap());
    assert_eq!(adapter.size_of_collection("missing").await.unwrap(), 0);
    assert!(probe.take_hash_writes().is_empty(), "A collection without storage must not be written to");

    let error = adapter.rename_index("missing", "by_title", "by_name").await.unwrap_err();
    assert_eq!(error.kind(), Kind::NotFound);
    assert_eq!(error.message(), "Collection not found");
}

#[utopia_async::test]
async fn test_renaming_an_index_the_collection_does_not_record_writes_nothing_and_reports_nothing_renamed() {
    let probe = probe_or_skip!();
    let adapter = adapter(&probe, DATABASE, &namespace("paths_rename_index")).await;
    create_notes(&adapter).await;
    adapter.create_index(NOTES, &key_index("by_title", &["title"]), &[], &[]).await.unwrap();
    probe.take_hash_writes();

    assert!(!adapter.rename_index(NOTES, "absent", "other").await.unwrap());
    assert!(probe.take_hash_writes().is_empty());

    assert!(adapter.rename_index(NOTES, "by_title", "by_name").await.unwrap());
    assert_eq!(probe.take_hash_writes().len(), 1);
}

#[utopia_async::test]
async fn test_renaming_an_index_the_collection_already_renamed_reports_it_renamed() {
    let probe = probe_or_skip!();
    let adapter = adapter(&probe, DATABASE, &namespace("paths_renamed_index")).await;
    create_notes(&adapter).await;
    adapter.create_index(NOTES, &key_index("by_name", &["title"]), &[], &[]).await.unwrap();
    probe.take_hash_writes();

    assert!(adapter.rename_index(NOTES, "by_title", "by_name").await.unwrap());
    assert!(probe.take_hash_writes().is_empty());
}

#[utopia_async::test]
async fn test_get_sequences_back_fills_only_the_documents_that_lack_one() {
    let probe = probe_or_skip!();
    let adapter = adapter(&probe, DATABASE, &namespace("paths_sequences")).await;
    create_notes(&adapter).await;
    let stored = adapter
        .create_document(&collection(NOTES), doc(json!({"$id": "stored", "$permissions": [], "title": "a"})))
        .await
        .unwrap();

    assert!(adapter.get_sequences(&collection(NOTES), vec![]).await.unwrap().is_empty());

    let documents = adapter
        .get_sequences(
            &collection(NOTES),
            vec![
                doc(json!({"$id": "stored"})),
                doc(json!({"$id": "missing"})),
                doc(json!({"$id": "given", "$sequence": "99"})),
            ],
        )
        .await
        .unwrap();
    assert_eq!(documents[0].sequence(), stored.sequence());
    assert_eq!(documents[1].sequence(), None);
    assert_eq!(documents[2].sequence(), Some(&s("99")));

    let complete =
        adapter.get_sequences(&collection(NOTES), vec![doc(json!({"$id": "given", "$sequence": "99"}))]).await.unwrap();
    assert_eq!(complete[0].sequence(), Some(&s("99")));
}

#[utopia_async::test]
async fn test_get_sequences_reports_a_failing_pipeline() {
    let probe = probe_or_skip!();
    probe.fault("GET", "", Fault::Lost("connection lost"));
    let adapter = Redis::new(probe.clone());

    let error = adapter.get_sequences(&collection(NOTES), vec![doc(json!({"$id": "first"}))]).await.unwrap_err();
    assert_eq!(error.kind(), Kind::Transaction);
    assert_eq!(error.message(), "Failed to load sequences: connection lost");
}

// 8.3.6 (RedisAdapterPathsTest; Adapter/Redis.php:1621-1634): a bound the stored value crosses answers false.
#[utopia_async::test]
async fn test_increment_guards_of_the_adapter() {
    let probe = probe_or_skip!();
    let adapter = adapter(&probe, DATABASE, &namespace("paths_increment")).await;
    adapter.create_collection(NOTES, &[Attribute::double("count")], &[]).await.unwrap();
    adapter
        .create_document(&collection(NOTES), doc(json!({"$id": "whole", "$permissions": [], "count": 10})))
        .await
        .unwrap();
    adapter
        .create_document(&collection(NOTES), doc(json!({"$id": "fraction", "$permissions": [], "count": 10.5})))
        .await
        .unwrap();

    for (id, stored) in [("whole", Value::Int(10)), ("fraction", Value::Float(10.5))] {
        let at = "2026-01-01 00:00:00.000";
        assert!(
            !adapter
                .increase_document_attribute(
                    &collection(NOTES),
                    id,
                    "count",
                    Value::Int(1),
                    at,
                    None,
                    Some(Value::Int(5))
                )
                .await
                .unwrap()
        );
        assert!(
            !adapter
                .increase_document_attribute(
                    &collection(NOTES),
                    id,
                    "count",
                    Value::Int(-1),
                    at,
                    Some(Value::Int(20)),
                    None
                )
                .await
                .unwrap()
        );
        let document = adapter.get_document(&collection(NOTES), id, vec![], false).await.unwrap();
        assert!(document.get("count").unwrap().strict_eq(&stored), "{id}");
    }

    let error = adapter
        .increase_document_attribute(
            &collection(NOTES),
            "vanished",
            "count",
            Value::Int(1),
            "2026-01-01 00:00:00.000",
            None,
            None,
        )
        .await
        .unwrap_err();
    assert_eq!(error.kind(), Kind::NotFound);
    assert_eq!(error.message(), "Document not found");
}

#[utopia_async::test]
async fn test_renaming_an_attribute_on_an_empty_collection_or_to_its_own_name() {
    let probe = probe_or_skip!();
    let adapter = adapter(&probe, DATABASE, &namespace("paths_rename_attribute")).await;
    create_notes(&adapter).await;

    assert!(adapter.rename_attribute(NOTES, "title", "heading").await.unwrap());
    adapter
        .create_document(&collection(NOTES), doc(json!({"$id": "first", "$permissions": [], "heading": "kept"})))
        .await
        .unwrap();

    assert!(adapter.rename_attribute(NOTES, "heading", "heading").await.unwrap());
    let first = adapter.get_document(&collection(NOTES), "first", vec![], false).await.unwrap();
    assert_eq!(first.get("heading"), Some(&s("kept")));
}

#[utopia_async::test]
async fn test_unvalidated_null_candidate_and_unsupported_method() {
    let probe = probe_or_skip!();
    let adapter = adapter(&probe, DATABASE, &namespace("paths_null_candidate")).await;
    create_notes(&adapter).await;
    for (id, title) in [("first", "x"), ("second", "y")] {
        adapter
            .create_document(&collection(NOTES), doc(json!({"$id": id, "$permissions": [], "title": title})))
            .await
            .unwrap();
    }

    let values: utopia_query::Array =
        [utopia_query::Value::Null, utopia_query::Value::Str("x".into())].into_iter().collect();
    let not_equal = Query::new(utopia_query::Method::NotEqual, "title", values, "");
    let found = adapter.find(&collection(NOTES), vec![not_equal], Find::default()).await.unwrap();
    assert!(found.is_empty(), "A null candidate makes NOT IN unknown for every row");

    let exists: utopia_query::Array = [utopia_query::Value::Str("title".into())].into_iter().collect();
    let error = adapter.find(&collection(NOTES), vec![Query::exists(exists)], Find::default()).await.unwrap_err();
    assert_eq!(error.kind(), Kind::Query);
    assert_eq!(error.message(), "Query method not supported by Redis adapter: exists");
}

#[utopia_async::test]
async fn test_unique_index_compares_array_values_by_content() {
    let probe = probe_or_skip!();
    let adapter = adapter(&probe, DATABASE, &namespace("paths_array_unique")).await;
    adapter.create_collection(NOTES, &[Attribute::string("tags", 16).array(true)], &[]).await.unwrap();
    adapter.create_index(NOTES, &unique("unique_tags", &["tags"]), &[], &[]).await.unwrap();
    adapter
        .create_document(&collection(NOTES), doc(json!({"$id": "first", "$permissions": [], "tags": ["a", "b"]})))
        .await
        .unwrap();
    adapter
        .create_document(&collection(NOTES), doc(json!({"$id": "other", "$permissions": [], "tags": ["b", "a"]})))
        .await
        .unwrap();

    let error = adapter
        .create_document(&collection(NOTES), doc(json!({"$id": "second", "$permissions": [], "tags": ["a", "b"]})))
        .await
        .unwrap_err();
    assert!(error.is_a(Kind::Duplicate));
}

#[utopia_async::test]
async fn test_a_cursor_without_an_order_pages_by_sequence() {
    let probe = probe_or_skip!();
    let adapter = adapter(&probe, DATABASE, &namespace("paths_cursor")).await;
    create_notes(&adapter).await;
    for id in ["first", "second", "third"] {
        adapter
            .create_document(&collection(NOTES), doc(json!({"$id": id, "$permissions": [], "title": id})))
            .await
            .unwrap();
    }
    let second = adapter.get_document(&collection(NOTES), "second", vec![], false).await.unwrap();
    let mut cursor = Array::new();
    cursor.set(ArrayKey::from("$sequence"), second.sequence().unwrap().clone());

    let after = Find { cursor: cursor.clone(), ..Find::default() };
    assert_eq!(ids(&adapter.find(&collection(NOTES), vec![], after).await.unwrap()), ["third"]);
    let before = Find { cursor, cursor_direction: CursorDirection::Before, ..Find::default() };
    assert_eq!(ids(&adapter.find(&collection(NOTES), vec![], before).await.unwrap()), ["first"]);
}

#[utopia_async::test]
async fn test_renaming_a_many_to_many_key_between_collections_without_definitions_renames_nothing() {
    let probe = probe_or_skip!();
    let ns = namespace("paths_no_definitions");
    let adapter = adapter(&probe, DATABASE, &ns).await;
    create_notes(&adapter).await;
    adapter.create_collection("tags", &[Attribute::string("name", 64)], &[]).await.unwrap();
    let prefix = format!("{KEY_PREFIX}:{ns}:");
    let before = snapshot(&probe, &prefix).await;

    let relationship = Relationship::many_to_many("tags").two_way(true).key("tags").two_way_key("notes");
    let update =
        relationship::Update { key: Some("labels".into()), two_way_key: Some("entries".into()), ..Default::default() };
    assert!(
        adapter
            .relationships()
            .unwrap()
            .update_relationship(NOTES, &relationship, RelationshipSide::Parent, &update)
            .await
            .unwrap()
    );

    assert_eq!(before, snapshot(&probe, &prefix).await, "without stored definitions there is no junction to rename");
}

#[utopia_async::test]
async fn test_renaming_an_attribute_leaves_an_object_path_index_whose_filtered_name_matches() {
    let probe = probe_or_skip!();
    let adapter = adapter(&probe, DATABASE, &namespace("paths_object_path_index")).await;
    adapter
        .create_collection(
            NOTES,
            &[Attribute::object("meta"), Attribute::string("metacolour", 64)],
            &[unique("unique_colour", &["meta.colour"])],
        )
        .await
        .unwrap();
    adapter
        .create_document(
            &collection(NOTES),
            doc(json!({"$id": "first", "$permissions": [], "meta": {"colour": "red"}})),
        )
        .await
        .unwrap();

    assert!(adapter.rename_attribute(NOTES, "metacolour", "shade").await.unwrap());

    let error = adapter
        .create_document(
            &collection(NOTES),
            doc(json!({"$id": "second", "$permissions": [], "meta": {"colour": "red"}})),
        )
        .await
        .expect_err(
            "An index on meta.colour must not follow a rename of metacolour, whose name it only matches once filtered",
        );
    assert_eq!(error.kind(), Kind::Unique);
    assert!(error.is_a(Kind::Duplicate));
}

#[utopia_async::test]
async fn test_a_renamed_relationship_key_keeps_its_composite_unique_index() {
    let probe = probe_or_skip!();
    let name = namespace("paths_relationship_index");
    let adapter = adapter(&probe, DATABASE, &name).await;
    for id in ["owners", "pets"] {
        adapter.create_collection(id, &[Attribute::string("name", 64)], &[]).await.unwrap();
    }
    let relationship = Relationship::many_to_one("owners").key("owner").two_way_key("pets");
    let relationships = adapter.relationships().unwrap();
    assert!(relationships.create_relationship("pets", &relationship).await.unwrap());
    adapter.create_index("pets", &unique("unique_owner_name", &["owner", "name"]), &[], &[]).await.unwrap();
    assert_eq!(stored_indexes(&probe, &name, "pets").await, listed(&[("unique_owner_name", &["owner", "name"])]));
    adapter
        .create_document(&collection("owners"), doc(json!({"$id": "alice", "$permissions": [], "name": "Alice"})))
        .await
        .unwrap();
    adapter
        .create_document(
            &collection("pets"),
            doc(json!({"$id": "rex", "$permissions": [], "name": "Rex", "owner": "alice"})),
        )
        .await
        .unwrap();

    let update = relationship::Update { key: Some("keeper".into()), ..Default::default() };
    assert!(relationships.update_relationship("pets", &relationship, RelationshipSide::Parent, &update).await.unwrap());
    assert_eq!(
        stored_indexes(&probe, &name, "pets").await,
        listed(&[("unique_owner_name", &["keeper", "name"])]),
        "The stored unique index must follow the relationship key it covers to its new name"
    );

    let error = adapter
        .create_document(
            &collection("pets"),
            doc(json!({"$id": "fido", "$permissions": [], "name": "Rex", "keeper": "alice"})),
        )
        .await
        .expect_err(
            "A duplicate pair over the renamed relationship key must still be refused by the composite unique index",
        );
    assert_eq!(error.kind(), Kind::Unique);
    assert!(error.is_a(Kind::Duplicate));
    let rex = adapter.get_document(&collection("pets"), "rex", vec![], false).await.unwrap();
    assert_eq!(rex.get("keeper"), Some(&s("alice")));
}

async fn shared_database(probe: &redis_probe::Probe, name: &str, shared: bool) -> Database {
    let authorization = Authorization::new(true);
    authorization.disable();
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let database = Database::new(Arc::new(Redis::new(probe.clone())), cache);
    database.set_authorization(Arc::new(authorization));
    database.set_database(DATABASE).set_namespace(&namespace(name));
    database.set_shared_tables(shared);
    database.create(None).await.unwrap();
    database
}

async fn create_notes_for(database: &Database, key: &str, tenant: Value) {
    database.set_tenant(tenant);
    let notes = Collection::create(
        NOTES,
        "",
        vec![Attribute::string("title", 64)],
        vec![key_index(key, &["title"])],
        None,
        false,
        Array::new(),
    )
    .unwrap();
    database.create_collection(notes).await.unwrap();
}

#[utopia_async::test]
async fn test_shared_indexes_are_the_keys_listed_by_definitions_the_owner_does_not_own() {
    let probe = probe_or_skip!();
    let database = shared_database(&probe, "paths_shared_indexes", true).await;
    for (key, tenant) in [("Other", Value::Int(2)), ("Own", Value::Int(1)), ("Listed", Value::Null)] {
        create_notes_for(&database, key, tenant).await;
    }

    for (case, owner, expected) in [
        ("tenant 1", Value::Int(1), ["listed", "other"]),
        ("tenant 2", Value::Int(2), ["listed", "own"]),
        ("no tenant", Value::Null, ["other", "own"]),
    ] {
        let mut shared = database.adapter().shared_indexes(NOTES, &owner).await.unwrap();
        shared.sort();
        assert_eq!(shared, expected, "{case}: the definition the owner holds is left out, whichever tenant is current");
    }
    assert!(database.adapter().shared_indexes("missing", &Value::Int(1)).await.unwrap().is_empty());
}

#[utopia_async::test]
async fn test_shared_indexes_are_none_without_shared_tables() {
    let probe = probe_or_skip!();
    let database = shared_database(&probe, "paths_unshared_indexes", false).await;
    create_notes_for(&database, "own", Value::Null).await;

    assert!(database.adapter().shared_indexes(NOTES, &Value::Int(1)).await.unwrap().is_empty());
    assert!(database.adapter().shared_indexes(NOTES, &Value::Null).await.unwrap().is_empty());
}

const VARIANTS: [(&str, bool); 2] = [("plain", false), ("shared", true)];

async fn variant_database(probe: &redis_probe::Probe, name: &str, variant: &str, shared: bool) -> Database {
    let database = shared_database(probe, &format!("{name}_{variant}"), shared).await;
    if shared {
        database.set_tenant(Value::Int(1));
    }
    database
}

async fn create_notes_with(database: &Database, attributes: Vec<Attribute>, indexes: Vec<Index>) {
    let notes = Collection::create(NOTES, "", attributes, indexes, None, false, Array::new()).unwrap();
    database.create_collection(notes).await.unwrap();
}

fn listed(indexes: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    indexes
        .iter()
        .map(|(id, attributes)| {
            ((*id).to_owned(), attributes.iter().map(|attribute| (*attribute).to_owned()).collect())
        })
        .collect()
}

async fn stored_indexes(probe: &redis_probe::Probe, name: &str, collection: &str) -> Vec<(String, Vec<String>)> {
    let prefix = format!("{KEY_PREFIX}:{name}:{DATABASE}:");
    let meta = format!("{prefix}meta:{collection}");
    let Some(Content::Hash(fields)) = snapshot(probe, &prefix).await.remove(&meta) else {
        panic!("{meta} must be the stored meta hash of {collection}");
    };
    let (_, indexes) =
        fields.into_iter().find(|(field, _)| field == "indexes").expect("the meta hash must store an indexes field");
    let records: Vec<serde_json::Value> =
        serde_json::from_str(&indexes).expect("the indexes field must be a JSON list of index records");
    records
        .iter()
        .map(|record| {
            let id = record["$id"].as_str().expect("an index record must have a string $id").to_owned();
            let attributes = record["attributes"]
                .as_array()
                .expect("an index record must list its attributes")
                .iter()
                .map(|attribute| attribute.as_str().expect("an indexed attribute must be a string").to_owned())
                .collect();
            (id, attributes)
        })
        .collect()
}

#[utopia_async::test]
async fn test_deleting_an_attribute_drops_and_shrinks_its_indexes_in_the_stored_index_list() {
    let probe = probe_or_skip!();
    for (variant, shared) in VARIANTS {
        let database = variant_database(&probe, "paths_delete_shrinks_indexes", variant, shared).await;
        create_notes_with(
            &database,
            vec![Attribute::string("a", 64), Attribute::string("b", 64), Attribute::string("c", 64)],
            vec![key_index("only_a", &["a"]), key_index("pair", &["a", "b"]), key_index("keep", &["c"])],
        )
        .await;
        let name = database.namespace();

        database.delete_attribute(NOTES, "a").await.unwrap();
        assert_eq!(
            stored_indexes(&probe, &name, NOTES).await,
            listed(&[("keep", &["c"]), ("pair", &["b"])]),
            "{variant}: the index left on no attribute is dropped, and the shrunk one is recreated after the untouched one"
        );

        database.delete_attribute(NOTES, "b").await.unwrap();
        database.delete_attribute(NOTES, "c").await.unwrap();
        assert_eq!(
            stored_indexes(&probe, &name, NOTES).await,
            listed(&[]),
            "{variant}: no index outlives the last attribute it covered"
        );
    }
}

#[utopia_async::test]
async fn test_renaming_an_attribute_through_the_database_renames_it_in_the_stored_index_list() {
    let probe = probe_or_skip!();
    for (variant, shared) in VARIANTS {
        let database = variant_database(&probe, "paths_rename_indexed_attribute", variant, shared).await;
        create_notes_with(&database, vec![Attribute::string("name", 64)], vec![key_index("by_name", &["name"])]).await;
        let name = database.namespace();

        database.rename_attribute(NOTES, "name", "verbose").await.unwrap();
        assert_eq!(
            stored_indexes(&probe, &name, NOTES).await,
            listed(&[("by_name", &["verbose"])]),
            "{variant}: renaming an attribute renames it in the stored index"
        );

        database
            .update_attribute(NOTES, "verbose", attribute::Update { key: Some("renamed".into()), ..Default::default() })
            .await
            .unwrap();
        assert_eq!(
            stored_indexes(&probe, &name, NOTES).await,
            listed(&[("by_name", &["renamed"])]),
            "{variant}: updating an attribute's key renames it in the stored index"
        );
    }
}

#[utopia_async::test]
async fn test_deleting_a_renamed_array_attribute_drops_its_index_from_the_stored_index_list() {
    let probe = probe_or_skip!();
    for (variant, shared) in VARIANTS {
        let database = variant_database(&probe, "paths_renamed_array_index", variant, shared).await;
        create_notes_with(&database, vec![Attribute::string("cards", 64).array(true)], vec![]).await;
        database
            .create_index(NOTES, Index::key("idx_cards", ["cards"], vec![Some(64)], vec![]).unwrap())
            .await
            .unwrap();
        let name = database.namespace();

        database.rename_attribute(NOTES, "cards", "cards_new").await.unwrap();
        assert_eq!(
            stored_indexes(&probe, &name, NOTES).await,
            listed(&[("idx_cards", &["cards_new"])]),
            "{variant}: the array index follows its attribute to the new name"
        );

        database.delete_attribute(NOTES, "cards_new").await.unwrap();
        assert_eq!(
            stored_indexes(&probe, &name, NOTES).await,
            listed(&[]),
            "{variant}: deleting the renamed array attribute drops its index"
        );
    }
}
