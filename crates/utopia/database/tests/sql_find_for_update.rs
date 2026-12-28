//! A locking find (`Find::for_update`) locks the rows it reads until the
//! transaction ends, where the engine has row locks, and refuses the reads
//! whose rows are not the collection's own: joins, aggregations and
//! `DISTINCT`.
//!
//! The server dialects build their statements over an in-memory SQLite
//! connection, each recorded and stopped, as PHP's test stubs `PDO`; a
//! server it can reach also runs a locking find.
//!
//! PHP: `tests/unit/Adapter/FindForUpdateTest.php`.

#![cfg(feature = "sqlite")]

use std::sync::{Arc, Mutex};

use utopia_database::adapter::sql::driver::{Config, Connection};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::adapter::{Adapter, Find};
use utopia_database::hook::Transform;
use utopia_database::value::Array;
use utopia_database::{
    Attribute, Authorization, Collection, Database, Document, Error, Event, Kind, Query, Result, Value,
};
use utopia_query::OrderDirection;

const COLLECTION: &str = "collection";

const REFUSAL: &str = "Cannot lock documents for update when join, aggregate or distinct queries are present";

const HINT: &str = "IGNORE INDEX FOR ORDER BY (PRIMARY)";

const LOCKING: [Engine; 3] = [Engine::MariaDb, Engine::MySql, Engine::Postgres];

const ENGINES: [Engine; 4] = [Engine::MariaDb, Engine::MySql, Engine::Postgres, Engine::Sqlite];

/// Records each statement and stops it.
struct Stop(Arc<Mutex<Vec<String>>>);

impl Transform for Stop {
    fn transform(&self, _event: Event, query: String) -> Result<String> {
        self.0.lock().unwrap().push(query);
        Err(Error::database("stopped"))
    }
}

fn collection() -> Collection {
    Collection::create(COLLECTION, "", vec![Attribute::string("title", 64)], vec![], None, false, Array::new()).unwrap()
}

fn locking() -> Find {
    Find { for_update: true, ..Find::default() }
}

fn by_sequence(for_update: bool) -> Find {
    Find {
        order_attributes: vec!["$sequence".to_owned()],
        order_types: vec![OrderDirection::Asc],
        for_update,
        ..Find::default()
    }
}

/// An adapter of `engine`'s dialect over an in-memory SQLite connection,
/// authorization off, that records its statements and runs none.
async fn adapter(engine: Engine, shared: bool) -> (Sql, Arc<Mutex<Vec<String>>>) {
    let adapter = Sql::new(engine, Connection::connect(Config::memory()).await.unwrap());
    adapter.set_database("database");
    adapter.set_namespace("namespace");
    if shared {
        adapter.set_shared_tables(true);
        adapter.set_tenant(Value::Int(7));
    }
    let authorization = Authorization::new(true);
    authorization.disable();
    adapter.set_authorization(Arc::new(authorization));
    let statements = Arc::new(Mutex::new(Vec::new()));
    adapter.add_transform("stop", Arc::new(Stop(statements.clone())));
    (adapter, statements)
}

/// The statements `find()` prepares for `queries` and `options` on `engine`.
async fn statements(engine: Engine, shared: bool, queries: Vec<Query>, options: Find) -> Vec<String> {
    statements_of(&collection(), engine, shared, queries, options).await
}

/// The statements `find()` of `collection` prepares for `queries` and `options` on `engine`.
async fn statements_of(
    collection: &Collection,
    engine: Engine,
    shared: bool,
    queries: Vec<Query>,
    options: Find,
) -> Vec<String> {
    let (adapter, statements) = adapter(engine, shared).await;
    let error = adapter.find(collection, queries, options).await.unwrap_err();
    assert_eq!(error.message(), "stopped", "{engine:?}: the transform stops the read");
    statements.lock().unwrap().clone()
}

fn locks(statement: &str) -> bool {
    statement.trim_end().ends_with("FOR UPDATE")
}

fn title() -> Vec<Query> {
    vec![Query::equal("title", ["value"])]
}

#[utopia_async::test]
async fn a_locking_find_reads_its_rows_for_update() {
    for engine in LOCKING {
        let statements = statements(engine, false, title(), locking()).await;
        assert_eq!(statements.len(), 1, "{engine:?}: a locking find prepares exactly one statement");
        assert!(locks(&statements[0]), "{engine:?}: a locking find ends its statement with FOR UPDATE: {statements:?}");
    }
}

#[utopia_async::test]
async fn a_plain_find_does_not_lock_its_rows() {
    for engine in ENGINES {
        let statements = statements(engine, false, title(), Find::default()).await;
        assert_eq!(statements.len(), 1, "{engine:?}: a plain find prepares exactly one statement");
        assert!(!statements[0].contains("FOR UPDATE"), "{engine:?}: a plain find does not lock: {statements:?}");
    }
}

#[utopia_async::test]
async fn an_unfiltered_locking_find_leaves_the_fast_path_and_locks() {
    for engine in LOCKING {
        let plain = statements(engine, false, vec![], by_sequence(false)).await;
        let locked = statements(engine, false, vec![], by_sequence(true)).await;

        assert_eq!(plain.len(), 1, "{engine:?}");
        assert_eq!(locked.len(), 1, "{engine:?}");
        assert!(!plain[0].contains("FOR UPDATE"), "{engine:?}: the fast path does not lock: {plain:?}");
        assert!(locks(&locked[0]), "{engine:?}: the unfiltered locking find still locks its rows: {locked:?}");
    }
}

#[utopia_async::test]
async fn a_deep_page_of_a_shared_table_locks_the_rows_it_returns() {
    for engine in [Engine::MariaDb, Engine::MySql] {
        let page = |for_update| Find { limit: Some(25), offset: Some(1_000), ..by_sequence(for_update) };
        let plain = statements(engine, true, vec![], page(false)).await;
        let locked = statements(engine, true, vec![], page(true)).await;

        assert!(plain[0].contains("STRAIGHT_JOIN"), "{engine:?}: a deep page reads its ids first: {plain:?}");
        assert_eq!(locked.len(), 1, "{engine:?}");
        assert!(!locked[0].contains("STRAIGHT_JOIN"), "{engine:?}: a locking page reads its rows directly: {locked:?}");
        assert!(locks(&locked[0]), "{engine:?}: {locked:?}");
    }
}

/// A bounded page of a project's users keeps the index hint that stops it reading in primary
/// key order, and still ends with the lock: the hint is spliced into `FROM`, never after it.
#[utopia_async::test]
async fn a_locking_page_of_users_keeps_the_index_hint_and_locks_last() {
    let users =
        Collection::create("users", "", vec![Attribute::string("title", 64)], vec![], None, false, Array::new())
            .unwrap();
    for engine in [Engine::MariaDb, Engine::MySql] {
        let page = |for_update| Find { limit: Some(25), ..by_sequence(for_update) };
        let plain = statements_of(&users, engine, true, vec![], page(false)).await;
        let locked = statements_of(&users, engine, true, vec![], page(true)).await;

        assert!(plain[0].contains(HINT), "{engine:?}: a page of users carries the hint: {plain:?}");
        assert_eq!(locked.len(), 1, "{engine:?}");
        assert!(locked[0].contains(HINT), "{engine:?}: a locking page of users keeps the hint: {locked:?}");
        assert!(locks(&locked[0]), "{engine:?}: FOR UPDATE ends the hinted statement: {locked:?}");
    }
}

/// InnoDB locks every row it examines, so a locking read of given documents names the index that
/// finds them, and never locks another tenant's rows. PHP: `testALockingFindUsesTheIndexOfTheIdsItNames`.
#[utopia_async::test]
async fn a_locking_find_of_given_documents_reads_their_index() {
    let ids = |attribute: &str| vec![Query::equal(attribute, ["1", "2"])];
    for engine in [Engine::MariaDb, Engine::MySql] {
        for (queries, index) in [(ids("$sequence"), Some("`PRIMARY`")), (ids("$id"), Some("`_uid`")), (title(), None)] {
            let locked = statements(engine, true, queries.clone(), locking()).await;
            let plain = statements(engine, true, queries, Find::default()).await;
            match index {
                Some(index) => {
                    let hint = format!(" FORCE INDEX ({index}) WHERE ");
                    assert!(locked[0].contains(&hint), "{engine:?}: {locked:?}");
                }
                None => assert!(!locked[0].contains("FORCE INDEX"), "{engine:?}: {locked:?}"),
            }
            assert!(locks(&locked[0]), "{engine:?}: {locked:?}");
            assert!(!plain[0].contains("FORCE INDEX"), "{engine:?}: a plain find leaves the index to the engine");
        }
    }
    let postgres = statements(Engine::Postgres, true, ids("$sequence"), locking()).await;
    assert!(!postgres[0].contains("FORCE INDEX"), "{postgres:?}");
}

async fn assert_refused(queries: Vec<Query>) {
    for engine in ENGINES {
        let (adapter, statements) = adapter(engine, false).await;
        let error = adapter.find(&collection(), queries.clone(), locking()).await.unwrap_err();

        assert_eq!(error.kind(), Kind::Query, "{engine:?}: {}", error.message());
        assert_eq!(error.message(), REFUSAL, "{engine:?}");
        assert!(statements.lock().unwrap().is_empty(), "{engine:?}: a refused locking find prepares no statement");
    }
}

#[utopia_async::test]
async fn a_locking_find_with_a_join_is_refused() {
    let on = vec![Query::on("$id", "customerId", "=")];
    assert_refused(vec![Query::join("orders", "order", on).unwrap()]).await;
}

#[utopia_async::test]
async fn a_locking_find_with_an_aggregation_is_refused() {
    assert_refused(vec![Query::count("*", "")]).await;
}

#[utopia_async::test]
async fn a_locking_find_with_distinct_is_refused() {
    assert_refused(vec![Query::distinct()]).await;
}

/// An adapter without `Capability::UpdateLock` leaves `FOR UPDATE` out of a locking find, which
/// SQLite would refuse as a syntax error, and reads the row.
#[utopia_async::test]
async fn a_locking_find_on_an_adapter_without_row_locks_reads_the_row() {
    let adapter = Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap();
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
    let database = Database::new(Arc::new(adapter), cache);
    database.set_authorization(Arc::new(Authorization::new(false)));
    database.set_database("locking").set_namespace("locking");
    database.create(None).await.unwrap();
    let sessions =
        Collection::create("sessions", "", vec![Attribute::string("expiry", 32)], vec![], None, false, Array::new())
            .unwrap();
    database.create_collection(sessions).await.unwrap();
    let mut session = Document::default();
    session.put("$id", Value::from("session"));
    session.put("expiry", Value::from("2099"));
    database.create_document("sessions", session).await.unwrap();

    let sessions = database.get_collection("sessions").await.unwrap();
    let documents =
        database.adapter().find(&sessions, vec![Query::equal("$id", ["session"])], locking()).await.unwrap();

    assert_eq!(documents.len(), 1, "a locking find on SQLite returns the stored row");
    assert_eq!(documents[0].id(), "session");
    assert_eq!(documents[0].get("expiry"), Some(&Value::from("2099")), "a locking find returns the stored value");
}

/// An adapter of `engine` on the compat stack with the collection created
/// and one document stored (`None`, with a note, when it is unreachable).
async fn stored(engine: Engine, shared: bool) -> Option<Sql> {
    let config = match engine {
        Engine::Sqlite => Config::memory(),
        Engine::Postgres => Config::postgres("localhost", 16432).user("root").password("password"),
        Engine::MariaDb => Config::mysql("localhost", 16306).user("root").password("password"),
        Engine::MySql => Config::mysql("localhost", 16307).user("root").password("password"),
    };
    let adapter = match Sql::connect(engine, config).await {
        Ok(adapter) => adapter,
        Err(error) => {
            eprintln!("skipping {engine:?}: {}", error.message());
            return None;
        }
    };
    let name = format!("find_for_update_{}", if shared { "shared" } else { "dedicated" });
    adapter.set_database(&name);
    adapter.set_namespace("namespace");
    adapter.set_shared_tables(shared);
    if shared {
        adapter.set_tenant(Value::Int(7));
    }
    let _ = adapter.delete(&name).await;
    adapter.create(&name).await.unwrap();
    adapter.create_collection(COLLECTION, collection().attributes().unwrap(), &[]).await.unwrap();
    let mut document = Document::default();
    document.put("$id", Value::from("stored"));
    document.put("$permissions", Value::Array(Array::new()));
    document.put("$createdAt", Value::from("2026-01-01 00:00:00.000"));
    document.put("$updatedAt", Value::from("2026-01-01 00:00:00.000"));
    document.put("title", Value::from("value"));
    adapter.create_document(&collection(), document).await.unwrap();
    let authorization = Authorization::new(true);
    authorization.disable();
    adapter.set_authorization(Arc::new(authorization));
    Some(adapter)
}

async fn a_locking_find_reads_the_stored_row(engine: Engine) {
    for shared in [false, true] {
        let Some(adapter) = stored(engine, shared).await else { return };

        for options in [locking(), by_sequence(true)] {
            let queries = if options.order_attributes.is_empty() { title() } else { vec![] };
            let documents = adapter.find(&collection(), queries, options).await.unwrap();

            assert_eq!(documents.len(), 1, "{engine:?} shared={shared}");
            assert_eq!(documents[0].id(), "stored", "{engine:?} shared={shared}");
        }
    }
}

#[cfg(feature = "mariadb")]
#[utopia_async::test]
async fn a_locking_find_reads_the_stored_row_on_mariadb() {
    a_locking_find_reads_the_stored_row(Engine::MariaDb).await;
}

#[cfg(feature = "mysql")]
#[utopia_async::test]
async fn a_locking_find_reads_the_stored_row_on_mysql() {
    a_locking_find_reads_the_stored_row(Engine::MySql).await;
}

#[cfg(feature = "postgres")]
#[utopia_async::test]
async fn a_locking_find_reads_the_stored_row_on_postgres() {
    a_locking_find_reads_the_stored_row(Engine::Postgres).await;
}
