//! PHP: `Attributes\CreateReturnsStoredTest`, `Attributes\RenamePathsTest`,
//! `Attributes\UpdateAttributeTest`, `Attributes\RelaxRequiredTest`,
//! `Attributes\CreateAttributesRollbackTest`, `Attributes\CheckAttributeTest`
//! and `Attributes\AdapterRefusalTest`, on Memory.

use std::sync::Arc;

use super::{attribute_keys, collection, memory};
use crate::adapter::Adapter;
use crate::adapter::memory::Memory;
use crate::adapter::memory::store::{get_array, k};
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
use crate::value::{Array, ArrayKey, Str, Value, to_text};

async fn stored(db: &Database, collection: &str, key: &str) -> Attribute {
    db.get_collection(collection)
        .await
        .unwrap()
        .attributes()
        .unwrap()
        .iter()
        .find(|a| a.key == key)
        .cloned()
        .unwrap_or_else(|| panic!("attribute {key} is missing from the metadata"))
}

fn array(pairs: &[(&str, Value)]) -> Array {
    pairs.iter().map(|(key, value)| (ArrayKey::Str(Str::from(*key)), value.clone())).collect()
}

fn from_array(pairs: &[(&str, Value)]) -> Attribute {
    Attribute::from_array(&array(pairs)).unwrap()
}

fn s(v: &str) -> Value {
    Value::Str(Str::from(v))
}

fn document(pairs: &[(&str, Value)]) -> Document {
    let mut document = Document::empty();
    for (key, value) in pairs {
        document.set(*key, value.clone()).unwrap();
    }
    document
}

/// `Collection::create($id, attributes: ..., indexes: ..., permissions:
/// [create(any), read(any)])`.
fn permitted(id: &str, attributes: Vec<Attribute>, indexes: Vec<Index>) -> Collection {
    let any = Role::any();
    let permissions = vec![Permission::create(&any), Permission::read(&any)];
    Collection::create(id, "", attributes, indexes, Some(permissions), true, Array::new()).unwrap()
}

/// The `[key, attributes]` of the collection's indexes.
async fn index_attributes(database: &Database, collection: &str) -> Vec<(String, Vec<String>)> {
    let collection = database.get_collection(collection).await.unwrap();
    collection.indexes().unwrap().iter().map(|index| (index.key.clone(), index.attributes.clone())).collect()
}

fn pairs(expected: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    expected
        .iter()
        .map(|(key, attributes)| {
            ((*key).to_owned(), attributes.iter().map(|attribute| (*attribute).to_owned()).collect())
        })
        .collect()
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
                from_array(&[("key", s("at")), ("type", s("datetime")), ("signed", Value::Bool(true))]),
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
                    from_array(&[("key", s("seen")), ("type", s("datetime"))]),
                    Attribute::integer("count"),
                ],
            )
            .await
            .unwrap();
        assert_eq!(created.iter().map(|a| a.key.as_str()).collect::<Vec<_>>(), ["title", "seen", "count"]);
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
        let attribute: Array = [(key("key"), s("at")), (key("type"), s("datetime"))].into_iter().collect();
        let mut data = Array::new();
        data.set(key(document::ID), s("events"));
        data.set(key(collection::ATTRIBUTES), Value::Array(Array::from_list(vec![Value::Array(attribute)])));
        db.create_collection(Collection::from_array(data).unwrap()).await.unwrap();
        assert_eq!(db.get_collection("events").await.unwrap().attributes().unwrap()[0].filters, ["datetime"]);
    });
}

async fn renamable() -> Database {
    let (_, database) = memory().await;
    let items = permitted(
        "items",
        vec![Attribute::string("name", 64), Attribute::string("code", 16)],
        vec![Index::key("name_code", ["name", "code"], Vec::new(), Vec::new()).unwrap()],
    );
    database.create_collection(items).await.unwrap();
    let read = Value::Array(Array::from_list(vec![s(&Permission::read(&Role::any()))]));
    let first =
        document(&[(document::ID, s("first")), (document::PERMISSIONS, read), ("name", s("First")), ("code", s("f"))]);
    database.create_document("items", first).await.unwrap();
    database
}

/// The two paths that rename an attribute (`renames()`).
#[derive(Clone, Copy, Debug)]
enum Rename {
    ByRenameAttribute,
    ByUpdateAttribute,
}

impl Rename {
    const PATHS: [Rename; 2] = [Rename::ByRenameAttribute, Rename::ByUpdateAttribute];

    async fn apply(self, database: &Database, collection: &str, old: &str, new: &str) {
        let renamed = match self {
            Rename::ByRenameAttribute => database.rename_attribute(collection, old, new).await,
            Rename::ByUpdateAttribute => {
                let update = Update { key: Some(new.to_owned()), ..Update::default() };
                database.update_attribute(collection, old, update).await.map(|_| ())
            }
        };
        renamed.unwrap_or_else(|error| panic!("{self:?} of '{old}' to '{new}' failed: {}", error.message()));
    }
}

/// A collection `dotted` holding `attributes` and a unique index on the
/// declared dotted attribute `a.b`.
fn dotted(attributes: Vec<Attribute>) -> Collection {
    permitted("dotted", attributes, vec![Index::unique("unique_ab", ["a.b"], Vec::new(), Vec::new()).unwrap()])
}

/// Creates `first` and then `second` with the same `title`, asserting the
/// unique index refuses the second.
async fn assert_title_is_unique(database: &Database, rename: Rename) {
    database.create_document("dotted", document(&[(document::ID, s("first")), ("title", s("same"))])).await.unwrap();
    let error = database
        .create_document("dotted", document(&[(document::ID, s("second")), ("title", s("same"))]))
        .await
        .expect_err("the unique index must refuse a second document with the same title");
    assert!(error.is_a(Kind::Duplicate), "{rename:?}: {}", error.message());
}

/// `$this->data[$this->key($collection)]['indexes'][$index]['attributes']`.
fn indexed_attributes(memory: &Memory, collection: &str, index: &str) -> Vec<String> {
    let data = memory.data();
    let path = [k(&memory.storage_key(collection)), k("indexes"), k(index), k("attributes")];
    let attributes = get_array(&data, &path).unwrap_or_else(|| panic!("index {index} is missing from the adapter"));
    attributes.values().map(to_text).collect()
}

async fn assert_renamed(db: &Database) {
    let collection = db.get_collection("items").await.unwrap();
    assert_eq!(collection.attributes().unwrap().iter().map(|a| a.key.as_str()).collect::<Vec<_>>(), ["title", "code"]);
    assert_eq!(collection.indexes().unwrap()[0].attributes, ["title", "code"]);
    let document = db.get_document("items", "first", Vec::new(), false).await.unwrap();
    assert_eq!(document.get("title"), Some(&s("First")));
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

#[test]
fn renaming_onto_a_key_in_use_is_a_duplicate() {
    block_on(async {
        let db = renamable().await;
        assert!(db.rename_attribute("items", "name", "code").await.unwrap_err().is_a(Kind::Duplicate));
        let update = Update { key: Some("code".to_owned()), ..Update::default() };
        assert!(db.update_attribute("items", "name", update).await.unwrap_err().is_a(Kind::Duplicate));
    });
}

#[test]
fn a_rename_follows_an_index_naming_the_attribute_in_another_case() {
    block_on(async {
        for rename in Rename::PATHS {
            let database = renamable().await;
            database
                .create_index("items", Index::key("code_name", ["code", "Name"], Vec::new(), Vec::new()).unwrap())
                .await
                .unwrap();

            rename.apply(&database, "items", "name", "title").await;

            let indexes = index_attributes(&database, "items").await;
            assert_eq!(indexes[0].1, ["title", "code"], "{rename:?}");
            assert_eq!(
                indexes[1].1,
                ["code", "title"],
                "{rename:?}: the index follows the rename whatever the case it names the attribute in"
            );
        }
    });
}

#[test]
fn a_rename_keeps_the_unique_index_of_a_declared_dotted_attribute() {
    block_on(async {
        for rename in Rename::PATHS {
            let (_, database) = memory().await;
            database.create_collection(dotted(vec![Attribute::string("a.b", 64)])).await.unwrap();

            rename.apply(&database, "dotted", "a.b", "title").await;

            assert_eq!(index_attributes(&database, "dotted").await[0].1, ["title"], "{rename:?}");
            assert_title_is_unique(&database, rename).await;
        }
    });
}

#[test]
fn a_rename_keeps_the_unique_index_of_a_declared_dotted_attribute_beside_its_head() {
    block_on(async {
        for rename in Rename::PATHS {
            for head in [Attribute::string("a", 64), Attribute::object("a")] {
                let (_, database) = memory().await;
                database.create_collection(dotted(vec![head.clone(), Attribute::string("a.b", 64)])).await.unwrap();

                rename.apply(&database, "dotted", "a.b", "title").await;

                assert_eq!(index_attributes(&database, "dotted").await[0].1, ["title"], "{rename:?} beside {head:?}");
                assert_title_is_unique(&database, rename).await;
            }
        }
    });
}

#[test]
fn a_rolled_back_rename_restores_the_indexed_attribute_as_declared() {
    block_on(async {
        let (adapter, database) = memory().await;
        database.create_collection(dotted(vec![Attribute::string("a.b", 64)])).await.unwrap();
        let memory = adapter.memory();

        memory.start_transaction().await.unwrap();
        memory.rename_attribute("dotted", "a.b", "title").await.unwrap();
        assert_eq!(indexed_attributes(memory, "dotted", "unique_ab"), ["title"]);
        memory.rollback_transaction().await.unwrap();

        assert_eq!(
            indexed_attributes(memory, "dotted", "unique_ab"),
            ["a.b"],
            "the rollback restores the attribute as the index declared it"
        );
    });
}

#[test]
fn a_rename_leaves_an_index_on_an_object_path_that_filters_the_same() {
    block_on(async {
        for rename in Rename::PATHS {
            let (_, database) = memory().await;
            let notes = permitted(
                "notes",
                vec![Attribute::object("meta"), Attribute::string("metacolour", 64)],
                vec![Index::unique("unique_colour", ["meta.colour"], Vec::new(), Vec::new()).unwrap()],
            );
            database.create_collection(notes).await.unwrap();

            rename.apply(&database, "notes", "metacolour", "tint").await;

            assert_eq!(index_attributes(&database, "notes").await[0].1, ["meta.colour"], "{rename:?}");
            let red = || Value::Array(array(&[("colour", s("red"))]));
            let first = document(&[(document::ID, s("first")), ("meta", red()), ("tint", s("blue"))]);
            database.create_document("notes", first).await.unwrap();
            let second = document(&[(document::ID, s("second")), ("meta", red()), ("tint", s("green"))]);
            let error = database
                .create_document("notes", second)
                .await
                .expect_err("the unique index on meta.colour must refuse a second red document");
            assert!(error.is_a(Kind::Duplicate), "{rename:?}: {}", error.message());
        }
    });
}

async fn updatable() -> (Arc<Intercepted>, Database) {
    let (adapter, db) = memory().await;
    let items = permitted(
        "items",
        vec![Attribute::string("name", 64).default(s("none")), Attribute::string("code", 16).required(true)],
        Vec::new(),
    );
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
        assert_eq!(updated.default, s("none"));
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
        db.update_attribute("items", "name", Update { default: default(s("other")), ..Update::default() })
            .await
            .unwrap();
        assert_eq!(stored(&db, "items", "name").await.default, s("other"));
    });
}

#[test]
fn a_default_on_a_required_attribute_is_refused() {
    block_on(async {
        let (_, db) = updatable().await;
        let error =
            db.update_attribute("items", "code", Update { default: default(s("x")), ..Update::default() }).await;
        assert_eq!(error.unwrap_err().message(), "Cannot set a default value on a required attribute");
        assert_eq!(stored(&db, "items", "code").await.default, Value::Null);

        let error = db
            .update_attribute(
                "items",
                "name",
                Update { required: Some(true), default: default(s("kept")), ..Update::default() },
            )
            .await;
        assert_eq!(error.unwrap_err().message(), "Cannot set a default value on a required attribute");
        let name = stored(&db, "items", "name").await;
        assert!(!name.required);
        assert_eq!(name.default, s("none"));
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
                Update { required: Some(false), default: default(s("x")), ..Update::default() },
            )
            .await
            .unwrap();
        assert!(!updated.required);
        assert_eq!(stored(&db, "items", "code").await.default, s("x"));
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
            .set(document::PERMISSIONS, Value::Array(Array::from_list(vec![s(&Permission::read(&Role::any()))])))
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

#[test]
fn an_attribute_under_twin_indexes_a_shrink_left_is_updated() {
    block_on(async {
        let (_, database) = updatable().await;
        database.create_attribute("items", Attribute::string("extra", 64)).await.unwrap();
        let indexes = vec![
            Index::key("pair", ["name", "extra"], Vec::new(), Vec::new()).unwrap(),
            Index::unique("single", ["name"], Vec::new(), Vec::new()).unwrap(),
            Index::key("triple", ["name", "code", "extra"], Vec::new(), Vec::new()).unwrap(),
            Index::key("reversed", ["code", "name"], Vec::new(), Vec::new()).unwrap(),
        ];
        database.create_indexes("items", indexes).await.unwrap();
        database.delete_attribute("items", "extra").await.unwrap();

        assert_eq!(
            index_attributes(&database, "items").await,
            pairs(&[
                ("pair", &["name"]),
                ("single", &["name"]),
                ("triple", &["name", "code"]),
                ("reversed", &["code", "name"])
            ]),
            "the shrink must leave a key and unique twin on [name] and a reordered twin on [name, code]"
        );

        let name = database.update_attribute("items", "name", Update { size: Some(128), ..Update::default() }).await;
        assert_eq!(name.unwrap().size, Some(128));
        let code = database.update_attribute("items", "code", Update { size: Some(32), ..Update::default() }).await;
        assert_eq!(code.unwrap().size, Some(32));
        assert_eq!(stored(&database, "items", "name").await.size, Some(128));
        assert_eq!(stored(&database, "items", "code").await.size, Some(32));
    });
}

#[test]
fn updating_an_attribute_revalidates_only_the_indexes_that_name_it() {
    block_on(async {
        let (_, database) = updatable().await;
        database
            .create_collection(collection("books", vec![Attribute::string("title", 64)], Vec::new()))
            .await
            .unwrap();
        let books = Relationship::one_to_many("books").key("books").two_way(true).two_way_key("item");
        database.create_relationship("items", books).await.unwrap();
        let legacy = Index::key("legacy", ["books", "name"], Vec::new(), Vec::new()).unwrap();
        database.skip_validation(database.create_index("items", legacy)).await.unwrap();

        let code = database.update_attribute("items", "code", Update { size: Some(32), ..Update::default() }).await;
        assert_eq!(
            code.map(|attribute| attribute.size).map_err(|error| error.message().to_owned()),
            Ok(Some(32)),
            "an index that does not name the attribute must not block its update"
        );

        let error = database
            .update_attribute("items", "name", Update { size: Some(128), ..Update::default() })
            .await
            .expect_err(
                "an index naming a relationship without a column must refuse an update to its other attributes",
            );
        assert_eq!(
            (error.kind(), error.message()),
            (Kind::Index, "Cannot index relationship \"books\": its value is stored on the related collection.")
        );

        assert_eq!(
            stored(&database, "items", "name").await.size,
            Some(64),
            "the refused update must leave the attribute as it was"
        );
    });
}

#[test]
fn renaming_an_object_attribute_under_an_indexed_path_is_refused() {
    block_on(async {
        let (_, database) = updatable().await;
        database.create_attribute("items", Attribute::object("meta")).await.unwrap();
        database
            .create_index("items", Index::key("by_city", ["meta.city"], Vec::new(), Vec::new()).unwrap())
            .await
            .unwrap();

        let error = database
            .update_attribute("items", "meta", Update { key: Some("details".to_owned()), ..Update::default() })
            .await
            .expect_err("renaming an object attribute must be refused while an index still names a path under it");
        assert_eq!((error.kind(), error.message()), (Kind::Index, "Invalid index attribute \"meta.city\" not found"));

        assert_eq!(
            stored(&database, "items", "meta").await.key,
            "meta",
            "the refused rename must leave the attribute as it was"
        );
        assert_eq!(
            index_attributes(&database, "items").await,
            pairs(&[("by_city", &["meta.city"])]),
            "the refused rename must leave the index path as it was"
        );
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
        document.set(document::ID, s("nameless")).unwrap();
        document
            .set(document::PERMISSIONS, Value::Array(Array::from_list(vec![s(&Permission::read(&Role::any()))])))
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

fn strings(keys: &[&str]) -> Vec<Attribute> {
    keys.iter().map(|k| Attribute::string(*k, 32)).collect()
}

fn dropped(adapter: &Intercepted, locked: &[&str]) -> Vec<String> {
    adapter
        .calls_of("deleteAttribute")
        .into_iter()
        .filter_map(|c| match c {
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
        let error = db.create_attributes("profiles", strings(&["title", "nick", "bio"])).await.unwrap_err();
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
        let error = db.create_attributes("profiles", strings(&["title", "nick"])).await.unwrap_err();
        assert_eq!(
            error.message(),
            "Failed to persist metadata after retries for attributes creation: metadata store is read-only"
        );
        assert_eq!(dropped(&adapter, &[]), ["title", "nick"]);
        adapter.off();
        assert!(attribute_keys(&db, "profiles").await.is_empty());
        let created = db.create_attributes("profiles", strings(&["title", "nick"])).await.unwrap();
        assert_eq!(created.iter().map(|a| a.key.as_str()).collect::<Vec<_>>(), ["title", "nick"]);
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
        let error = db.create_attributes("profiles", strings(&["nick", "title"])).await.unwrap_err();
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
        let error = db.create_attributes("profiles", strings(&["nick", "title"])).await.unwrap_err();
        assert_eq!(error.kind(), Kind::TypeError);
        assert_eq!(error.message(), "deleteAttribute(): Argument #2 ($id) must be of type string");
    });
}

/// Whether the metadata document holds an attribute keyed `key`.
fn holds_attribute(document: &Document, key: &str) -> bool {
    let Ok(collection) = Collection::from_document(document) else {
        return false;
    };
    collection.attributes().is_ok_and(|attributes| attributes.iter().any(|attribute| attribute.key == key))
}

#[test]
fn a_column_the_delete_rollback_cannot_recreate_is_reported_and_its_indexes_are_still_restored() {
    block_on(async {
        let (adapter, database) = memory().await;
        database.create_collection(collection("profiles", Vec::new(), Vec::new())).await.unwrap();
        database.create_attributes("profiles", strings(&["title", "nick"])).await.unwrap();
        database
            .create_index("profiles", Index::key("pair", ["title", "nick"], Vec::new(), Vec::new()).unwrap())
            .await
            .unwrap();
        adapter.on(|call| match call {
            Call::UpdateDocument { collection, document, .. }
                if collection.id() == crate::database::METADATA && !holds_attribute(document, "nick") =>
            {
                Some(Reply::Error(Error::new(Kind::Runtime, "metadata store is read-only")))
            }
            Call::CreateAttribute { .. } => {
                Some(Reply::Error(Error::new(Kind::Runtime, "Column 'nick' cannot be recreated")))
            }
            _ => None,
        });
        adapter.clear_calls();

        let error = database
            .delete_attribute("profiles", "nick")
            .await
            .expect_err("a failed metadata write must fail the delete");
        assert_eq!(
            error.message(),
            "Failed to persist metadata after retries for attribute deletion 'nick': metadata store is read-only \
             | Cleanup error: Column 'nick' cannot be recreated"
        );
        assert_eq!(error.previous().map(Error::message), Some("metadata store is read-only"));

        adapter.off();
        assert_eq!(attribute_keys(&database, "profiles").await, ["title", "nick"]);
        assert_eq!(
            index_attributes(&database, "profiles").await[0].1,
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
            pairs(&[("pair", &["title"]), ("pair", &["title", "nick"])]),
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
