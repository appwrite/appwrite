//! PHP: the Memory counterpart of `Adapter\RedisAdapterPathsTest::
//! testSharedIndexesAreTheKeysListedByDefinitionsTheOwnerDoesNotOwn`, over
//! `Memory::getSharedIndexes()`.

use std::sync::Arc;

use crate::adapter::Adapter;
use crate::attribute::Attribute;
use crate::collection::Collection;
use crate::database::Database;
use crate::database::testing::block_on;
use crate::database::testing_intercepted::Intercepted;
use crate::index::Index;
use crate::value::{Array, Str, Value};

const NOTES: &str = "notes";

async fn database(shared_tables: bool) -> (Arc<Intercepted>, Database) {
    let adapter = Intercepted::new();
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let database = Database::new(adapter.clone(), cache);
    database.authorization().add_role("any");
    database.set_database("utopiaTests").set_namespace("shared_indexes").set_shared_tables(shared_tables);
    database.create(None).await.expect("the database is created");
    (adapter, database)
}

/// The notes collection stored by tenant 2 (index `Other`), tenant 1
/// (`Own`) and no tenant (`Listed`), in that order.
async fn notes_of_three_owners(database: &Database) {
    for (key, tenant) in [("Other", Value::Int(2)), ("Own", Value::Int(1)), ("Listed", Value::Null)] {
        database.set_tenant(tenant);
        let collection = Collection::create(
            NOTES,
            "",
            vec![Attribute::string("title", 64)],
            vec![Index::key(key, ["title"], Vec::new(), Vec::new()).unwrap()],
            None,
            true,
            Array::new(),
        )
        .unwrap();
        database.create_collection(collection).await.unwrap();
    }
}

async fn shared(adapter: &Intercepted, collection: &str, owner: Option<Value>) -> Vec<String> {
    let mut shared = adapter.shared_indexes(collection, owner).await.unwrap();
    shared.sort();
    shared
}

#[test]
fn shared_indexes_are_the_keys_listed_by_definitions_the_owner_does_not_own() {
    block_on(async {
        let (adapter, database) = database(true).await;
        notes_of_three_owners(&database).await;

        let cases = [
            (Some(Value::Int(1)), vec!["listed", "other"]),
            (Some(Value::Int(2)), vec!["listed", "own"]),
            (None, vec!["other", "own"]),
        ];
        for (owner, expected) in cases {
            for current in [Value::Int(1), Value::Int(2), Value::Null] {
                database.set_tenant(current.clone());
                assert_eq!(
                    shared(&adapter, NOTES, owner.clone()).await,
                    expected,
                    "The definition {owner:?} holds is left out, whichever tenant ({current:?}) is current"
                );
            }
        }
    });
}

#[test]
fn shared_indexes_match_the_collection_id_whatever_its_case() {
    block_on(async {
        let (adapter, database) = database(true).await;
        notes_of_three_owners(&database).await;

        assert_eq!(shared(&adapter, "NOTES", Some(Value::Int(1))).await, ["listed", "other"]);
        assert_eq!(shared(&adapter, "Notes", None).await, ["other", "own"]);
        assert!(shared(&adapter, "books", None).await.is_empty(), "Another collection's definitions share nothing");
    });
}

#[test]
fn shared_indexes_tell_tenants_apart_by_identity() {
    block_on(async {
        let (adapter, database) = database(true).await;
        notes_of_three_owners(&database).await;

        assert_eq!(
            shared(&adapter, NOTES, Some(Value::Str(Str::from("1")))).await,
            ["listed", "other", "own"],
            "The tenant 1 is not identical to the owner \"1\""
        );
    });
}

#[test]
fn shared_indexes_are_empty_without_shared_tables() {
    block_on(async {
        let (adapter, database) = database(false).await;
        database
            .create_collection(
                Collection::create(
                    NOTES,
                    "",
                    vec![Attribute::string("title", 64)],
                    vec![Index::key("Own", ["title"], Vec::new(), Vec::new()).unwrap()],
                    None,
                    true,
                    Array::new(),
                )
                .unwrap(),
            )
            .await
            .unwrap();

        assert!(shared(&adapter, NOTES, Some(Value::Int(1))).await.is_empty());
        assert!(shared(&adapter, NOTES, None).await.is_empty());
    });
}
