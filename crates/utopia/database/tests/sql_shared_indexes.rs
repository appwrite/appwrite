//! `getSharedIndexes()`: the index keys other tenants' definitions of a
//! shared collection list, on the SQL engines and through the pools.
//!
//! PHP: `MariaDB::getSharedIndexes()` (SQLite and Postgres inherit
//! `Adapter::getSharedIndexes()`), `Pool::getSharedIndexes()`, and
//! `ReadWritePool::isWrite()`, which `READ_METHODS` leaves it out of.
//!
//! SQLite runs in memory; MariaDB and MySQL connect to the compat database
//! servers and are skipped when one is unreachable.

#![cfg(all(feature = "sqlite", feature = "mariadb", feature = "memory", feature = "pool"))]

mod probe;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use probe::Probe;
use utopia_database::adapter::Adapter;
use utopia_database::adapter::pool::{Pool, Pooled, ReadWritePool};
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::value::{Array, Value};
use utopia_database::{Attribute, Collection, Database, Index};
use utopia_pools::Stack;

const NOTES: &str = "notes";

fn namespace(engine: &str) -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_micros();
    format!("shared_{engine}_{now}_{}", NEXT.fetch_add(1, Ordering::SeqCst))
}

fn database(adapter: Arc<dyn Adapter>, namespace: &str, shared_tables: bool) -> Database {
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let database = Database::new(adapter, cache);
    database.authorization().add_role("any");
    database.set_database("utopiaTests").set_namespace(namespace).set_shared_tables(shared_tables);
    database
}

/// The notes collection stored by tenant 2 (index `Other`), tenant 1
/// (`Own`) and no tenant (`Listed`), in that order.
async fn notes_of_three_owners(database: &Database) {
    database.create(None).await.unwrap();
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

async fn shared(adapter: &dyn Adapter, collection: &str, owner: Option<Value>) -> Vec<String> {
    let mut shared = adapter.shared_indexes(collection, owner).await.unwrap();
    shared.sort();
    shared
}

async fn connect(engine: Engine) -> Option<Arc<Sql>> {
    let config = match engine {
        Engine::MariaDb => Config::mysql("localhost", 16306).user("root").password("password"),
        Engine::MySql => Config::mysql("localhost", 16307).user("root").password("password"),
        _ => Config::memory(),
    };
    match Sql::connect(engine, config).await {
        Ok(adapter) => Some(Arc::new(adapter)),
        Err(error) => {
            eprintln!("skipping: {}", error.message());
            None
        }
    }
}

async fn the_keys_other_tenants_list_are_shared(engine: Engine, name: &str) {
    let Some(adapter) = connect(engine).await else {
        return;
    };
    let database = database(adapter.clone(), &namespace(name), true);
    notes_of_three_owners(&database).await;

    for current in [Value::Int(1), Value::Int(2), Value::Null] {
        database.set_tenant(current.clone());
        assert_eq!(shared(adapter.as_ref(), NOTES, Some(Value::Int(1))).await, ["listed", "other"], "{current:?}");
        assert_eq!(shared(adapter.as_ref(), NOTES, Some(Value::Int(2))).await, ["listed", "own"], "{current:?}");
        assert_eq!(shared(adapter.as_ref(), NOTES, None).await, ["other", "own"], "{current:?}");
    }
    assert!(shared(adapter.as_ref(), "books", None).await.is_empty(), "Another collection's definitions share nothing");

    database.set_shared_tables(false);
    assert!(
        shared(adapter.as_ref(), NOTES, Some(Value::Int(1))).await.is_empty(),
        "Without shared tables no other tenant shares an index"
    );
}

#[utopia_async::test]
async fn test_mariadb_shares_the_keys_other_tenants_list() {
    the_keys_other_tenants_list_are_shared(Engine::MariaDb, "mariadb").await;
}

#[utopia_async::test]
async fn test_mysql_shares_the_keys_other_tenants_list() {
    the_keys_other_tenants_list_are_shared(Engine::MySql, "mysql").await;
}

#[utopia_async::test]
async fn test_sqlite_shares_no_index() {
    let adapter = connect(Engine::Sqlite).await.expect("SQLite in memory");
    let database = database(adapter.clone(), &namespace("sqlite"), true);
    notes_of_three_owners(&database).await;

    for owner in [Some(Value::Int(1)), Some(Value::Int(2)), None] {
        assert!(
            shared(adapter.as_ref(), NOTES, owner.clone()).await.is_empty(),
            "SQLite names each index after its tenant, so {owner:?} shares none"
        );
    }
}

type Connections = utopia_pools::Pool<Pooled, Stack<Pooled>>;

fn connections(probe: &Arc<Probe>) -> Connections {
    let name = probe.name.clone();
    let probe = probe.clone();
    utopia_pools::Pool::new(
        Stack::new(),
        &name,
        10,
        move || {
            let adapter = probe.clone() as Arc<dyn Adapter>;
            async move { Ok::<_, utopia_database::Error>(Pooled(adapter)) }
        },
        0.0,
    )
    .unwrap()
}

/// A probe whose Memory holds the notes of three owners.
async fn probe_with_notes(name: &str, namespace: &str) -> Arc<Probe> {
    let probe = Arc::new(Probe::new(name));
    notes_of_three_owners(&database(probe.clone(), namespace, true)).await;
    probe.clear_calls();
    probe
}

fn shared_tables_over<S: utopia_pools::Adapter<Pooled>>(pool: &Pool<S>, namespace: &str) {
    pool.set_database("utopiaTests");
    pool.set_namespace(namespace);
    pool.set_shared_tables(true);
    pool.set_tenant(Value::Int(1));
}

#[utopia_async::test]
async fn test_a_pool_delegates_shared_indexes_to_its_connection() {
    let namespace = namespace("pool");
    let probe = probe_with_notes("memory", &namespace).await;
    let pool = Pool::new(connections(&probe));
    shared_tables_over(&pool, &namespace);

    assert_eq!(shared(&pool, NOTES, Some(Value::Int(1))).await, ["listed", "other"]);
    assert_eq!(shared(&pool, NOTES, None).await, ["other", "own"]);
    assert_eq!(probe.calls().iter().filter(|call| **call == "getSharedIndexes").count(), 2);
}

#[utopia_async::test]
async fn test_a_read_write_pool_asks_its_write_pool_for_shared_indexes() {
    let namespace = namespace("read_write");
    let write = probe_with_notes("write", &namespace).await;
    let read = Arc::new(Probe::new("read"));
    let pool: ReadWritePool = Pool::read_write(connections(&write), connections(&read));
    shared_tables_over(&pool, &namespace);

    assert_eq!(shared(&pool, NOTES, Some(Value::Int(2))).await, ["listed", "own"]);
    assert!(write.calls().contains(&"getSharedIndexes"), "The write pool answers: {:?}", write.calls());
    assert!(!read.calls().contains(&"getSharedIndexes"), "The read pool is not asked: {:?}", read.calls());
}
