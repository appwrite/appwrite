//! PHP: `Attributes\CreateReturnsStoredTest`, `Attributes\RenamePathsTest`,
//! `Attributes\UpdateAttributeTest`, `Attributes\RelaxRequiredTest`,
//! `Attributes\CreateAttributesRollbackTest`, `Attributes\CheckAttributeTest`
//! and `Attributes\AdapterRefusalTest`, on Memory.

use std::sync::Arc;

use super::super::text;
use super::{attribute_keys, collection, lists, memory, unique};
use crate::adapter::Adapter;
use crate::adapter::memory::Memory;
use crate::attribute::{Attribute, Format, Patch, Update};
use crate::collection::{self, Collection};
use crate::database::Database;
use crate::database::testing::{Call, Reply, block_on};
use crate::database::testing_intercepted::Intercepted;
use crate::document::{self, Document};
use crate::error::{Error, Kind};
use crate::index::Index;
use crate::permission::Permission;
use crate::relationship::Relationship;
use crate::role::Role;
use crate::value::{Array, ArrayKey, Str, Value};

async fn stored(db: &Database, collection: &str, key: &str) -> Attribute {
    db.get_collection(collection)
        .await
        .unwrap()
        .attributes()
        .unwrap()
        .iter()
        .find(|attribute| attribute.key == key)
        .cloned()
        .unwrap_or_else(|| panic!("attribute {key} is missing from the metadata"))
}

fn from_array(pairs: &[(&str, Value)]) -> Attribute {
    let data: Array = pairs.iter().map(|(key, value)| (ArrayKey::Str(Str::from(*key)), value.clone())).collect();
    Attribute::from_array(&data).unwrap()
}

async fn items() -> (Arc<Intercepted>, Database) {
    let (adapter, db) = memory().await;
    db.create_collection(collection("items", Vec::new(), Vec::new())).await.unwrap();
    (adapter, db)
}

#[test]
fn create_attribute_returns_the_stored_model() {
    block_on(async {
        let (_, db) = items().await;
        let created = db
            .create_attribute(
                "items",
                from_array(&[("key", text("at")), ("type", text("datetime")), ("signed", Value::Bool(true))]),
            )
            .await
            .unwrap();
        assert_eq!(created.filters, ["datetime"]);
        assert!(!created.signed);
        assert_eq!(created, stored(&db, "items", "at").await);
    });
}

#[test]
fn create_attributes_returns_the_stored_models_in_order() {
    block_on(async {
        let (_, db) = items().await;
        let created = db
            .create_attributes(
                "items",
                vec![
                    Attribute::string("title", 32),
                    from_array(&[("key", text("seen")), ("type", text("datetime"))]),
                    Attribute::integer("count"),
                ],
            )
            .await
            .unwrap();
        assert_eq!(
            created.iter().map(|attribute| attribute.key.as_str()).collect::<Vec<_>>(),
            ["title", "seen", "count"]
        );
        for attribute in &created {
            assert_eq!(*attribute, stored(&db, "items", &attribute.key).await);
        }
        assert_eq!(created[1].filters, ["datetime"]);
    });
}

#[test]
fn create_attribute_refuses_a_duplicate_key_and_a_missing_collection() {
    block_on(async {
        let (_, db) = items().await;
        db.create_attribute("items", Attribute::string("title", 32)).await.unwrap();
        assert!(db.create_attribute("items", Attribute::string("title", 32)).await.unwrap_err().is_a(Kind::Duplicate));
        assert!(db.create_attribute("missing", Attribute::string("title", 32)).await.unwrap_err().is_a(Kind::NotFound));
    });
}

#[test]
fn create_collection_stores_the_type_filters() {
    block_on(async {
        let (_, db) = memory().await;
        let key = |k: &str| ArrayKey::Str(Str::from(k));
        let attribute: Array = [(key("key"), text("at")), (key("type"), text("datetime"))].into_iter().collect();
        let mut data = Array::new();
        data.set(key(document::ID), text("events"));
        data.set(key(collection::ATTRIBUTES), Value::Array(Array::from_list(vec![Value::Array(attribute)])));
        db.create_collection(Collection::from_array(data).unwrap()).await.unwrap();
        assert_eq!(db.get_collection("events").await.unwrap().attributes().unwrap()[0].filters, ["datetime"]);
    });
}

async fn renamable() -> Database {
    let (_, db) = memory().await;
    let any = Role::any();
    let items = Collection::create(
        "items",
        "",
        vec![Attribute::string("name", 64), Attribute::string("code", 16)],
        vec![Index::key("name_code", ["name", "code"], Vec::new(), Vec::new()).unwrap()],
        Some(vec![Permission::create(&any), Permission::read(&any)]),
        true,
        Array::new(),
    )
    .unwrap();
    db.create_collection(items).await.unwrap();
    let mut document = Document::empty();
    document.set(document::ID, text("first")).unwrap();
    document.set(document::PERMISSIONS, Value::Array(Array::from_list(vec![text(&Permission::read(&any))]))).unwrap();
    document.set("name", text("First")).unwrap();
    document.set("code", text("f")).unwrap();
    db.create_document("items", document).await.unwrap();
    db
}

async fn assert_renamed(db: &Database) {
    let collection = db.get_collection("items").await.unwrap();
    assert_eq!(
        collection.attributes().unwrap().iter().map(|attribute| attribute.key.as_str()).collect::<Vec<_>>(),
        ["title", "code"]
    );
    assert_eq!(collection.indexes().unwrap()[0].attributes, ["title", "code"]);
    let document = db.get_document("items", "first", Vec::new(), false).await.unwrap();
    assert_eq!(document.get("title"), Some(&text("First")));
    assert!(!document.has("name"));
}

#[test]
fn rename_attribute_renames() {
    block_on(async {
        let db = renamable().await;
        db.rename_attribute("items", "name", "title").await.unwrap();
        assert_renamed(&db).await;
    });
}

#[test]
fn update_attribute_with_a_key_renames() {
    block_on(async {
        let db = renamable().await;
        let updated =
            db.update_attribute("items", "name", Update { key: Some("title".to_owned()), ..Update::default() }).await;
        assert_eq!(updated.unwrap().key, "title");
        assert_renamed(&db).await;
    });
}

async fn assert_an_index_in_another_case_follows(rename: impl AsyncFnOnce(&Database)) {
    let db = renamable().await;
    db.create_index("items", Index::key("code_name", ["code", "Name"], Vec::new(), Vec::new()).unwrap()).await.unwrap();
    rename(&db).await;
    let indexes = db.get_collection("items").await.unwrap().indexes().unwrap().to_vec();
    assert_eq!(indexes[0].attributes, ["title", "code"]);
    assert_eq!(
        indexes[1].attributes,
        ["code", "title"],
        "the index follows the rename whatever the case it names the attribute in"
    );
}

#[test]
fn rename_attribute_follows_an_index_naming_the_attribute_in_another_case() {
    block_on(assert_an_index_in_another_case_follows(async |db: &Database| {
        db.rename_attribute("items", "name", "title").await.unwrap();
    }));
}

#[test]
fn update_attribute_follows_an_index_naming_the_attribute_in_another_case() {
    block_on(assert_an_index_in_another_case_follows(async |db: &Database| {
        db.update_attribute("items", "name", Update { key: Some("title".to_owned()), ..Update::default() })
            .await
            .unwrap();
    }));
}

#[derive(Clone, Copy)]
enum RenamePath {
    RenameAttribute,
    UpdateAttribute,
}

impl RenamePath {
    const ALL: [RenamePath; 2] = [RenamePath::RenameAttribute, RenamePath::UpdateAttribute];

    async fn rename(self, db: &Database, collection: &str, old: &str, new: &str) {
        match self {
            RenamePath::RenameAttribute => db.rename_attribute(collection, old, new).await.unwrap(),
            RenamePath::UpdateAttribute => {
                let update = Update { key: Some(new.to_owned()), ..Update::default() };
                db.update_attribute(collection, old, update).await.unwrap();
            }
        }
    }
}

async fn create_open_collection(db: &Database, id: &str, attributes: Vec<Attribute>, indexes: Vec<Index>) {
    let any = Role::any();
    let permissions = vec![Permission::create(&any), Permission::read(&any)];
    let definition = Collection::create(id, "", attributes, indexes, Some(permissions), true, Array::new()).unwrap();
    db.create_collection(definition).await.unwrap();
}

fn document_of(id: &str, values: Vec<(&str, Value)>) -> Document {
    let mut document = Document::empty();
    document.set(document::ID, text(id)).unwrap();
    for (key, value) in values {
        document.set(key, value).unwrap();
    }
    document
}

/// The attributes Memory holds for the index
/// (`$this->data[$this->key($collection)]['indexes'][$index]['attributes']`).
pub(super) fn indexed_attributes(memory: &Memory, collection: &str, index: &str) -> Option<Vec<String>> {
    let storage_key = memory.storage_key(collection);
    let mut value = Value::Array(memory.data());
    for segment in [storage_key.as_str(), "indexes", index, "attributes"] {
        value = match value {
            Value::Array(array) => array.get_str(segment).cloned()?,
            _ => return None,
        };
    }
    match value {
        Value::Array(attributes) => Some(attributes.values().map(crate::value::to_text).collect()),
        _ => None,
    }
}

async fn index_attributes(db: &Database, collection: &str) -> Vec<String> {
    db.get_collection(collection).await.unwrap().indexes().unwrap()[0].attributes.clone()
}

async fn assert_unique_title_is_enforced(db: &Database) {
    db.create_document("dotted", document_of("first", vec![("title", text("same"))])).await.unwrap();
    let error = db.create_document("dotted", document_of("second", vec![("title", text("same"))])).await.unwrap_err();
    assert!(error.is_a(Kind::Duplicate), "the renamed unique index still refuses a duplicate: {error:?}");
}

#[test]
fn a_rename_keeps_the_unique_index_of_a_declared_dotted_attribute() {
    block_on(async {
        for path in RenamePath::ALL {
            let (_, db) = memory().await;
            create_open_collection(
                &db,
                "dotted",
                vec![Attribute::string("a.b", 64)],
                vec![unique("unique_ab", &["a.b"])],
            )
            .await;
            path.rename(&db, "dotted", "a.b", "title").await;
            assert_eq!(index_attributes(&db, "dotted").await, ["title"]);
            assert_unique_title_is_enforced(&db).await;
        }
    });
}

#[test]
fn a_rename_keeps_the_unique_index_of_a_declared_dotted_attribute_beside_its_head() {
    block_on(async {
        for path in RenamePath::ALL {
            for head in [Attribute::string("a", 64), Attribute::object("a")] {
                let (_, db) = memory().await;
                create_open_collection(
                    &db,
                    "dotted",
                    vec![head, Attribute::string("a.b", 64)],
                    vec![unique("unique_ab", &["a.b"])],
                )
                .await;
                path.rename(&db, "dotted", "a.b", "title").await;
                assert_eq!(index_attributes(&db, "dotted").await, ["title"]);
                assert_unique_title_is_enforced(&db).await;
            }
        }
    });
}

#[test]
fn a_rolled_back_rename_restores_the_indexed_attribute_as_declared() {
    block_on(async {
        let (adapter, db) = memory().await;
        create_open_collection(&db, "dotted", vec![Attribute::string("a.b", 64)], vec![unique("unique_ab", &["a.b"])])
            .await;
        let memory = adapter.memory();
        memory.start_transaction().await.unwrap();
        memory.rename_attribute("dotted", "a.b", "title").await.unwrap();
        assert_eq!(indexed_attributes(memory, "dotted", "unique_ab"), Some(vec!["title".to_owned()]));
        memory.rollback_transaction().await.unwrap();
        assert_eq!(
            indexed_attributes(memory, "dotted", "unique_ab"),
            Some(vec!["a.b".to_owned()]),
            "the rollback restores the attribute as the index declared it"
        );
    });
}

#[test]
fn a_rename_leaves_an_index_on_an_object_path_that_filters_the_same() {
    block_on(async {
        for path in RenamePath::ALL {
            let (_, db) = memory().await;
            create_open_collection(
                &db,
                "notes",
                vec![Attribute::object("meta"), Attribute::string("metacolour", 64)],
                vec![unique("unique_colour", &["meta.colour"])],
            )
            .await;
            path.rename(&db, "notes", "metacolour", "tint").await;
            assert_eq!(index_attributes(&db, "notes").await, ["meta.colour"]);
            let meta = || Value::Array([(ArrayKey::Str(Str::from("colour")), text("red"))].into_iter().collect());
            db.create_document("notes", document_of("first", vec![("meta", meta()), ("tint", text("blue"))]))
                .await
                .unwrap();
            let error = db
                .create_document("notes", document_of("second", vec![("meta", meta()), ("tint", text("green"))]))
                .await
                .unwrap_err();
            assert!(error.is_a(Kind::Duplicate), "the object path index still refuses a duplicate: {error:?}");
        }
    });
}

#[test]
fn renaming_onto_a_key_in_use_is_a_duplicate() {
    block_on(async {
        let db = renamable().await;
        assert!(db.rename_attribute("items", "name", "code").await.unwrap_err().is_a(Kind::Duplicate));
        let update = Update { key: Some("code".to_owned()), ..Update::default() };
        assert!(db.update_attribute("items", "name", update).await.unwrap_err().is_a(Kind::Duplicate));
    });
}

async fn updatable() -> (Arc<Intercepted>, Database) {
    let (adapter, db) = memory().await;
    let any = Role::any();
    let items = Collection::create(
        "items",
        "",
        vec![Attribute::string("name", 64).default(text("none")), Attribute::string("code", 16).required(true)],
        Vec::new(),
        Some(vec![Permission::create(&any), Permission::read(&any)]),
        true,
        Array::new(),
    )
    .unwrap();
    db.create_collection(items).await.unwrap();
    (adapter, db)
}

fn default(value: Value) -> Patch<Value> {
    Patch::Set(value)
}

#[test]
fn unset_fields_keep_their_values() {
    block_on(async {
        let (_, db) = updatable().await;
        let updated =
            db.update_attribute("items", "name", Update { size: Some(128), ..Update::default() }).await.unwrap();
        assert_eq!(updated.size, Some(128));
        assert_eq!(updated.default, text("none"));
        assert!(!updated.required);
        assert_eq!(updated, stored(&db, "items", "name").await);
    });
}

#[test]
fn a_null_default_clears_the_default_and_a_value_sets_it() {
    block_on(async {
        let (_, db) = updatable().await;
        let updated =
            db.update_attribute("items", "name", Update { default: default(Value::Null), ..Update::default() }).await;
        assert_eq!(updated.unwrap().default, Value::Null);
        assert_eq!(stored(&db, "items", "name").await.default, Value::Null);
        db.update_attribute("items", "name", Update { default: default(text("other")), ..Update::default() })
            .await
            .unwrap();
        assert_eq!(stored(&db, "items", "name").await.default, text("other"));
    });
}

#[test]
fn a_default_on_a_required_attribute_is_refused() {
    block_on(async {
        let (_, db) = updatable().await;
        let error =
            db.update_attribute("items", "code", Update { default: default(text("x")), ..Update::default() }).await;
        assert_eq!(error.unwrap_err().message(), "Cannot set a default value on a required attribute");
        assert_eq!(stored(&db, "items", "code").await.default, Value::Null);

        let error = db
            .update_attribute(
                "items",
                "name",
                Update { required: Some(true), default: default(text("kept")), ..Update::default() },
            )
            .await;
        assert_eq!(error.unwrap_err().message(), "Cannot set a default value on a required attribute");
        let name = stored(&db, "items", "name").await;
        assert!(!name.required);
        assert_eq!(name.default, text("none"));
    });
}

#[test]
fn a_required_attribute_takes_a_default_when_made_optional_in_the_same_update() {
    block_on(async {
        let (_, db) = updatable().await;
        let updated = db
            .update_attribute(
                "items",
                "code",
                Update { required: Some(false), default: default(text("x")), ..Update::default() },
            )
            .await
            .unwrap();
        assert!(!updated.required);
        assert_eq!(stored(&db, "items", "code").await.default, text("x"));
    });
}

#[test]
fn making_an_attribute_required_clears_its_default() {
    block_on(async {
        let (_, db) = updatable().await;
        let updated = db.update_attribute("items", "name", Update { required: Some(true), ..Update::default() }).await;
        let updated = updated.unwrap();
        assert!(updated.required);
        assert_eq!(updated.default, Value::Null);
        assert_eq!(stored(&db, "items", "name").await.default, Value::Null);

        let (_, db) = updatable().await;
        let updated = db
            .update_attribute(
                "items",
                "name",
                Update { required: Some(true), default: default(Value::Null), ..Update::default() },
            )
            .await
            .unwrap();
        assert!(updated.required);
        assert_eq!(stored(&db, "items", "name").await.default, Value::Null);
    });
}

#[test]
fn making_an_attribute_optional_relaxes_its_column() {
    block_on(async {
        let (adapter, db) = updatable().await;
        db.update_attribute("items", "code", Update { required: Some(false), ..Update::default() }).await.unwrap();
        assert_eq!(adapter.count("relaxAttributeRequired"), 1);
        assert_eq!(adapter.count("updateAttribute"), 0);
        let mut document = Document::empty();
        document
            .set(document::PERMISSIONS, Value::Array(Array::from_list(vec![text(&Permission::read(&Role::any()))])))
            .unwrap();
        let created = db.create_document("items", document).await.unwrap();
        assert_eq!(created.get("code"), None);
        assert!(!stored(&db, "items", "code").await.required);
    });
}

#[test]
fn format_and_filters_are_replaced_and_an_unknown_format_is_refused() {
    block_on(async {
        let (_, db) = updatable().await;
        db.update_attribute(
            "items",
            "name",
            Update { format: Patch::Set(None), filters: Some(vec!["json".into()]), ..Update::default() },
        )
        .await
        .unwrap();
        let name = stored(&db, "items", "name").await;
        assert_eq!(name.format, None);
        assert_eq!(name.filters, ["json"]);

        let update = Update {
            format: Patch::Set(Some(Format::new("not-registered", Array::new()).unwrap())),
            ..Update::default()
        };
        assert!(db.update_attribute("items", "name", update).await.unwrap_err().is_a(Kind::Database));
    });
}

#[test]
fn updating_an_attribute_revalidates_only_the_indexes_that_name_it() {
    block_on(async {
        let (_, db) = updatable().await;
        db.create_collection(collection("books", vec![Attribute::string("title", 64)], Vec::new())).await.unwrap();
        db.create_relationship(
            "items",
            Relationship::one_to_many("books").key("books").two_way(true).two_way_key("item"),
        )
        .await
        .unwrap();
        let legacy = Index::key("legacy", ["books", "name"], Vec::new(), Vec::new()).unwrap();
        db.skip_validation(db.create_index("items", legacy)).await.unwrap();

        let updated = db.update_attribute("items", "code", Update { size: Some(32), ..Update::default() }).await;
        assert_eq!(
            updated.unwrap().size,
            Some(32),
            "an index that does not name the attribute must not block its update"
        );

        let error =
            db.update_attribute("items", "name", Update { size: Some(128), ..Update::default() }).await.unwrap_err();
        assert_eq!(
            (error.kind(), error.message()),
            (Kind::Index, "Cannot index relationship \"books\": its value is stored on the related collection."),
            "an index naming a relationship without a column must refuse an update to its other attributes"
        );
        assert_eq!(
            stored(&db, "items", "name").await.size,
            Some(64),
            "the refused update must leave the attribute as it was"
        );
    });
}

#[test]
fn renaming_an_object_attribute_under_an_indexed_path_is_refused() {
    block_on(async {
        let (_, db) = updatable().await;
        db.create_attribute("items", Attribute::object("meta")).await.unwrap();
        db.create_index("items", Index::key("by_city", ["meta.city"], Vec::new(), Vec::new()).unwrap()).await.unwrap();

        let update = Update { key: Some("details".to_owned()), ..Update::default() };
        let error = db.update_attribute("items", "meta", update).await.unwrap_err();
        assert_eq!(
            (error.kind(), error.message()),
            (Kind::Index, "Invalid index attribute \"meta.city\" not found"),
            "renaming an object attribute must be refused while an index still names a path under it"
        );

        assert_eq!(
            stored(&db, "items", "meta").await.key,
            "meta",
            "the refused rename must leave the attribute as it was"
        );
        let collection = db.get_collection("items").await.unwrap();
        let indexes: Vec<(&str, &[String])> = collection
            .indexes()
            .unwrap()
            .iter()
            .map(|index| (index.key.as_str(), index.attributes.as_slice()))
            .collect();
        assert_eq!(
            indexes,
            [("by_city", ["meta.city".to_owned()].as_slice())],
            "the refused rename must leave the index path as it was"
        );
    });
}

#[test]
fn missing_attributes_and_collections_are_not_found_and_an_empty_update_changes_nothing() {
    block_on(async {
        let (adapter, db) = updatable().await;
        let required = || Update { required: Some(true), ..Update::default() };
        assert!(db.update_attribute("items", "missing", required()).await.unwrap_err().is_a(Kind::NotFound));
        assert!(db.update_attribute("missing", "name", required()).await.unwrap_err().is_a(Kind::NotFound));
        let before = stored(&db, "items", "name").await;
        adapter.clear_calls();
        assert_eq!(db.update_attribute("items", "name", Update::default()).await.unwrap(), before);
        assert_eq!(stored(&db, "items", "name").await, before);
        assert_eq!(adapter.count("updateDocument"), 0);
    });
}

async fn relaxable() -> (Arc<Intercepted>, Database) {
    let (adapter, db) = memory().await;
    db.create_collection(collection("items", vec![Attribute::string("name", 64).required(true)], Vec::new()))
        .await
        .unwrap();
    (adapter, db)
}

#[test]
fn an_attribute_under_twin_indexes_a_shrink_left_is_updated() {
    block_on(async {
        let (_, db) = updatable().await;
        db.create_attribute("items", Attribute::string("extra", 64)).await.unwrap();
        db.create_indexes(
            "items",
            vec![
                Index::key("pair", ["name", "extra"], Vec::new(), Vec::new()).unwrap(),
                Index::unique("single", ["name"], Vec::new(), Vec::new()).unwrap(),
                Index::key("triple", ["name", "code", "extra"], Vec::new(), Vec::new()).unwrap(),
                Index::key("reversed", ["code", "name"], Vec::new(), Vec::new()).unwrap(),
            ],
        )
        .await
        .unwrap();
        db.delete_attribute("items", "extra").await.unwrap();

        let indexes: Vec<(String, Vec<String>)> = db
            .get_collection("items")
            .await
            .unwrap()
            .indexes()
            .unwrap()
            .iter()
            .map(|index| (index.key.clone(), index.attributes.clone()))
            .collect();
        let expected: Vec<(String, Vec<String>)> = [
            ("pair", vec!["name"]),
            ("single", vec!["name"]),
            ("triple", vec!["name", "code"]),
            ("reversed", vec!["code", "name"]),
        ]
        .into_iter()
        .map(|(key, attributes)| (key.to_owned(), attributes.into_iter().map(str::to_owned).collect()))
        .collect();
        assert_eq!(
            indexes, expected,
            "the shrink must leave a key and unique twin on [name] and a reordered twin on [name, code]"
        );

        let name = db.update_attribute("items", "name", Update { size: Some(128), ..Update::default() }).await;
        assert_eq!(name.unwrap().size, Some(128));
        let code = db.update_attribute("items", "code", Update { size: Some(32), ..Update::default() }).await;
        assert_eq!(code.unwrap().size, Some(32));
        assert_eq!(stored(&db, "items", "name").await.size, Some(128));
        assert_eq!(stored(&db, "items", "code").await.size, Some(32));
    });
}

#[test]
fn a_failed_or_refused_relax_leaves_the_attribute_required() {
    block_on(async {
        let (adapter, db) = relaxable().await;
        adapter.on(|call| {
            matches!(call, Call::RelaxAttributeRequired { .. })
                .then(|| Reply::Error(Error::database("Relaxing the column failed")))
        });
        let error = db.update_attribute("items", "name", Update { required: Some(false), ..Update::default() }).await;
        assert_eq!(error.unwrap_err().message(), "Relaxing the column failed");
        assert!(stored(&db, "items", "name").await.required);

        adapter.on(|call| matches!(call, Call::RelaxAttributeRequired { .. }).then_some(Reply::Bool(false)));
        let error = db.update_attribute("items", "name", Update { required: Some(false), ..Update::default() }).await;
        let error = error.unwrap_err();
        assert_eq!((error.kind(), error.message()), (Kind::Refused, "Failed to update attribute"));
        assert!(stored(&db, "items", "name").await.required);
    });
}

#[test]
fn a_relaxed_attribute_accepts_a_null() {
    block_on(async {
        let (_, db) = relaxable().await;
        let updated = db.update_attribute("items", "name", Update { required: Some(false), ..Update::default() }).await;
        assert!(!updated.unwrap().required);
        assert!(!stored(&db, "items", "name").await.required);
        let mut document = Document::empty();
        document.set(document::ID, text("nameless")).unwrap();
        document
            .set(document::PERMISSIONS, Value::Array(Array::from_list(vec![text(&Permission::read(&Role::any()))])))
            .unwrap();
        document.set("name", Value::Null).unwrap();
        assert_eq!(db.create_document("items", document).await.unwrap().id(), "nameless");
        assert_eq!(db.get_document("items", "nameless", Vec::new(), false).await.unwrap().get("name"), None);
    });
}

const PREFIX: &str =
    "Failed to persist metadata after retries and cleanup encountered errors for attributes creation: ";

/// Memory whose metadata writes fail and whose drops of `locked` columns
/// fail with `drop` (`Column '<key>' is locked` by default).
async fn rolling_back(locked: &'static [&'static str], drop: fn(&str) -> Error) -> (Arc<Intercepted>, Database) {
    let (adapter, db) = memory().await;
    db.create_collection(collection("profiles", Vec::new(), Vec::new())).await.unwrap();
    adapter.on(move |call| match call {
        Call::UpdateDocument { collection, .. } if collection.id() == crate::database::METADATA => {
            Some(Reply::Error(Error::new(Kind::Runtime, "metadata store is read-only")))
        }
        Call::DeleteAttribute { key, .. } if locked.contains(&key.as_str()) => Some(Reply::Error(drop(key))),
        _ => None,
    });
    (adapter, db)
}

/// String attributes of size 32.
fn short_strings(keys: &[&str]) -> Vec<Attribute> {
    keys.iter().map(|key| Attribute::string(*key, 32)).collect()
}

fn dropped(adapter: &Intercepted, locked: &[&str]) -> Vec<String> {
    adapter
        .calls_of("deleteAttribute")
        .into_iter()
        .filter_map(|call| match call {
            Call::DeleteAttribute { key, .. } if !locked.contains(&key.as_str()) => Some(key),
            _ => None,
        })
        .collect()
}

#[test]
fn cleanup_errors_for_every_column_that_could_not_be_dropped_follow_the_metadata_error() {
    block_on(async {
        let locked: &'static [&'static str] = &["nick", "bio"];
        let (adapter, db) = rolling_back(locked, |key| Error::database(format!("Column '{key}' is locked"))).await;
        let error = db.create_attributes("profiles", short_strings(&["title", "nick", "bio"])).await.unwrap_err();
        assert_eq!(
            error.message(),
            format!(
                "{PREFIX}metadata store is read-only | Cleanup errors: Column 'nick' is locked, Column 'bio' is locked"
            )
        );
        assert_eq!(error.previous().map(Error::message), Some("metadata store is read-only"));
        assert_eq!(dropped(&adapter, locked), ["title"]);
        adapter.off();
        assert!(attribute_keys(&db, "profiles").await.is_empty());
    });
}

#[test]
fn a_clean_rollback_reports_only_the_metadata_error_and_lets_the_create_be_retried() {
    block_on(async {
        let (adapter, db) = rolling_back(&[], |key| Error::database(key.to_owned())).await;
        let error = db.create_attributes("profiles", short_strings(&["title", "nick"])).await.unwrap_err();
        assert_eq!(
            error.message(),
            "Failed to persist metadata after retries for attributes creation: metadata store is read-only"
        );
        assert_eq!(dropped(&adapter, &[]), ["title", "nick"]);
        adapter.off();
        assert!(attribute_keys(&db, "profiles").await.is_empty());
        let created = db.create_attributes("profiles", short_strings(&["title", "nick"])).await.unwrap();
        assert_eq!(created.iter().map(|attribute| attribute.key.as_str()).collect::<Vec<_>>(), ["title", "nick"]);
        assert_eq!(attribute_keys(&db, "profiles").await, ["title", "nick"]);
    });
}

#[test]
fn a_driver_error_while_dropping_a_column_is_collected_and_the_remaining_columns_are_still_dropped() {
    block_on(async {
        let locked: &'static [&'static str] = &["nick"];
        let (adapter, db) = rolling_back(locked, |key| {
            Error::new(Kind::Driver, format!("SQLSTATE[55P03]: lock not available on '{key}'"))
        })
        .await;
        let error = db.create_attributes("profiles", short_strings(&["nick", "title"])).await.unwrap_err();
        assert_eq!(
            error.message(),
            format!(
                "{PREFIX}metadata store is read-only | Cleanup errors: SQLSTATE[55P03]: lock not available on 'nick'"
            )
        );
        assert_eq!(dropped(&adapter, locked), ["title"]);
    });
}

#[test]
fn an_engine_error_while_dropping_a_column_escapes_the_rollback_unchanged() {
    block_on(async {
        let locked: &'static [&'static str] = &["nick"];
        let (_, db) = rolling_back(locked, |_| {
            Error::new(Kind::TypeError, "deleteAttribute(): Argument #2 ($id) must be of type string")
        })
        .await;
        let error = db.create_attributes("profiles", short_strings(&["nick", "title"])).await.unwrap_err();
        assert_eq!(error.kind(), Kind::TypeError);
        assert_eq!(error.message(), "deleteAttribute(): Argument #2 ($id) must be of type string");
    });
}

#[test]
fn a_column_the_delete_rollback_cannot_recreate_is_reported_and_its_indexes_are_still_restored() {
    block_on(async {
        let (adapter, db) = memory().await;
        db.create_collection(collection("profiles", Vec::new(), Vec::new())).await.unwrap();
        db.create_attributes("profiles", short_strings(&["title", "nick"])).await.unwrap();
        db.create_index("profiles", Index::key("pair", ["title", "nick"], Vec::new(), Vec::new()).unwrap())
            .await
            .unwrap();
        adapter.clear_calls();
        adapter.on(|call| match call {
            Call::UpdateDocument { collection, document, .. }
                if collection.id() == crate::database::METADATA && !lists(document, "nick") =>
            {
                Some(Reply::Error(Error::new(Kind::Runtime, "metadata store is read-only")))
            }
            Call::CreateAttribute { .. } => {
                Some(Reply::Error(Error::new(Kind::Runtime, "Column 'nick' cannot be recreated")))
            }
            _ => None,
        });

        let error = db.delete_attribute("profiles", "nick").await.unwrap_err();

        assert_eq!(
            error.message(),
            "Failed to persist metadata after retries for attribute deletion 'nick': metadata store is read-only | Cleanup error: Column 'nick' cannot be recreated"
        );
        assert_eq!(error.previous().map(Error::message), Some("metadata store is read-only"));
        adapter.off();
        assert_eq!(attribute_keys(&db, "profiles").await, ["title", "nick"]);
        let definition = db.get_collection("profiles").await.unwrap();
        assert_eq!(
            definition.indexes().unwrap()[0].attributes,
            ["title", "nick"],
            "the index is restored though the column is not"
        );
        let created: Vec<(String, Vec<String>)> = adapter
            .calls_of("createIndex")
            .into_iter()
            .filter_map(|call| match call {
                Call::CreateIndex { index, .. } => Some((index.key, index.attributes)),
                _ => None,
            })
            .collect();
        assert_eq!(
            created,
            [
                ("pair".to_owned(), vec!["title".to_owned()]),
                ("pair".to_owned(), vec!["title".to_owned(), "nick".to_owned()])
            ],
            "the delete shrinks the engine index and the rollback rebuilds it on both columns"
        );
    });
}

#[test]
fn the_check_counts_the_collections_attributes_against_the_limit() {
    block_on(async {
        let (adapter, db) = memory().await;
        let limits = crate::adapter::Adapter::limits(adapter.as_ref());
        adapter.set_limits(crate::adapter::Limits { attributes: limits.default_attributes + 4, ..(*limits).clone() });
        db.create_collection(collection(
            "items",
            vec![Attribute::string("first", 16), Attribute::string("second", 16), Attribute::string("third", 16)],
            Vec::new(),
        ))
        .await
        .unwrap();
        assert!(db.check_attribute("items", &Attribute::string("fourth", 16), &[]).await.unwrap());
        db.create_attribute("items", Attribute::string("fourth", 16)).await.unwrap();
        assert!(db.check_attribute("items", &Attribute::string("fifth", 16), &[]).await.unwrap_err().is_a(Kind::Limit));
        assert_eq!(attribute_keys(&db, "items").await, ["first", "second", "third", "fourth"]);
        assert!(
            db.check_attribute("missing", &Attribute::string("first", 16), &[]).await.unwrap_err().is_a(Kind::NotFound)
        );
    });
}

#[test]
fn pending_attributes_count_towards_the_limit() {
    block_on(async {
        let (adapter, db) = memory().await;
        let limits = crate::adapter::Adapter::limits(adapter.as_ref());
        adapter.set_limits(crate::adapter::Limits { attributes: limits.default_attributes + 4, ..(*limits).clone() });
        db.create_collection(collection(
            "items",
            vec![Attribute::string("first", 16), Attribute::string("second", 16), Attribute::string("third", 16)],
            Vec::new(),
        ))
        .await
        .unwrap();
        let pending = [Attribute::string("fourth", 16)];
        assert!(
            db.check_attribute("items", &Attribute::string("fifth", 16), &pending).await.unwrap_err().is_a(Kind::Limit)
        );
        assert_eq!(attribute_keys(&db, "items").await, ["first", "second", "third"]);
    });
}

#[test]
fn attributes_the_adapter_did_not_create_stay_out_of_the_metadata() {
    block_on(async {
        let (adapter, db) = items().await;
        adapter.on(|call| matches!(call, Call::CreateAttribute { .. }).then_some(Reply::Bool(false)));
        let error = db.create_attribute("items", Attribute::string("title", 64)).await.unwrap_err();
        assert_eq!((error.kind(), error.message()), (Kind::Refused, "Failed to create attribute"));
        assert!(attribute_keys(&db, "items").await.is_empty());

        adapter.on(|call| match call {
            Call::CreateAttributes { .. } => Some(Reply::Error(Error::duplicate("Attribute already exists"))),
            Call::CreateAttribute { attribute, .. } if attribute.key == "age" => {
                Some(Reply::Error(Error::mismatch("Attribute exists in the shared table with another type")))
            }
            _ => None,
        });
        let error = db
            .create_attributes("items", vec![Attribute::string("title", 64), Attribute::integer("age")])
            .await
            .unwrap_err();
        assert_eq!(error.kind(), Kind::Mismatch);
        adapter.off();
        assert!(attribute_keys(&db, "items").await.is_empty());
    });
}
