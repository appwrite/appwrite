//! A single write that the database gives up over a lock another writer holds stores nothing,
//! and an edition answers it with its own type for a request that applied nothing. On the
//! engines Cloud runs, with a real lock held by another connection.
//!
//! Needs `tests/compat/database/services.sh up`; without a server its engine is skipped, except
//! in CI's `database-crate` job.

mod support;

use std::net::TcpStream;
use std::sync::{Arc, Mutex};

use appwrite_core::database::Connections;
use appwrite_core::platform::{DatabaseFailure, Hooks};
use appwrite_core::{CustomType, ErrorType};
use serde_json::json;
use utopia_cache::Memory;
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Authorization, Database, PermissionType};

/// The schema Appwrite keeps its tables in.
const SCHEMA: &str = "appwrite";

static RETRY: CustomType =
    CustomType { name: "database_unavailable", code: 503, description: "Nothing was stored.", publish: false };
static UNKNOWN: CustomType =
    CustomType { name: "database_outcome_unknown", code: 503, description: "Read back.", publish: false };

/// An edition with its own types for a write that stored nothing and for one that may have.
struct Edition;

impl Hooks for Edition {
    fn database_failure(
        &self,
        failure: DatabaseFailure,
        _pool: Option<&str>,
        may_have_applied: bool,
    ) -> Option<ErrorType> {
        match failure {
            DatabaseFailure::Contention if !may_have_applied => Some(ErrorType::Custom(&RETRY)),
            DatabaseFailure::Contention => Some(ErrorType::Custom(&UNKNOWN)),
            _ => None,
        }
    }
}

/// The connections a pool opened.
type Opened = Arc<Mutex<Vec<Arc<Sql>>>>;

async fn connect(engine: Engine, port: u16) -> Result<Sql, utopia_database::Error> {
    let config = Config::mysql("127.0.0.1", port).user("root").password("password");
    Sql::connect(engine, config).await
}

/// The shortest wait for a lock, in the session each of `opened` has now: a connection that
/// was opened again has the server's own.
async fn wait_shortly(opened: &Opened) {
    let opened = opened.lock().unwrap().clone();
    for sql in opened {
        sql.driver_connection().lock().await.batch("SET SESSION innodb_lock_wait_timeout = 1").await.unwrap();
    }
}

/// A pool of one connection to the server on `port`, kept in `opened`.
fn pool(engine: Engine, port: u16, opened: Opened) -> Connections {
    let connect = move || {
        let opened = opened.clone();
        async move {
            let sql = Arc::new(connect(engine, port).await?);
            opened.lock().unwrap().push(sql.clone());
            Ok::<_, utopia_database::Error>(Pooled(sql))
        }
    };
    let channel = utopia_pools::Channel::new();
    Connections { pool: utopia_pools::Pool::new(channel, "database_db_main", 1, connect, 1.0).unwrap() }
}

async fn check(engine: Engine, port: u16) {
    if let Err(error) = TcpStream::connect(("127.0.0.1", port)) {
        let promised = std::env::var("GITHUB_JOB").as_deref() == Ok("database-crate");
        assert!(!promised, "{engine:?} missing: {error}");
        eprintln!("skipping {engine:?}: {error}");
        return;
    }
    let test = format!("lock-conflicts-{port}");
    let mut pools = support::pools(&test).await;
    let opened = Opened::default();
    let direct = pool(engine, port, opened.clone());
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let server = Database::new(Arc::new(Pool::new(direct.pool.clone())), cache);
    server.set_authorization(Arc::new(Authorization::new(false))).set_database(SCHEMA);
    // The schema's name is fixed, so one that exists is somebody else's, or left by a failed run.
    assert!(
        !server.exists(Some(SCHEMA)).await.unwrap(),
        "{engine:?} already has a database named {SCHEMA}: not touching it"
    );
    pools.insert("database_db_main".to_owned(), direct);
    let seeded = support::seed(&pools).await;
    let redis = support::fake_redis(Default::default());
    let platform = support::platform_with(&pools, Arc::new(Memory::new()), redis, None, "cloud", Arc::new(Edition))
        .await
        .module(&appwrite_databases::Databases);
    let key = support::key(&["documents.write", "rows.write"]);
    let headers = [("x-appwrite-key", key.as_str())];
    let stored = async || {
        let rows = seeded.db.find(&seeded.books, vec![], PermissionType::Read);
        let rows = seeded.db.authorization().skip(rows).await.unwrap();
        let mut rows: Vec<_> = rows.iter().map(|row| format!("{:?}", row.array_copy())).collect();
        rows.sort();
        rows
    };

    // Another writer: every row of the table, and the gaps between them, locked until it ends.
    let other = connect(engine, port).await.unwrap();
    let table = format!("`{SCHEMA}`.`{}_{}`", seeded.db.namespace(), seeded.books);
    let documents = "/v1/databases/legacy/collections/books/documents";
    let rows = "/v1/tablesdb/legacy/tables/books/rows";
    let mut before = stored().await;
    assert!(!before.is_empty());
    for (method, target, body) in [
        ("POST", documents.to_owned(), json!({"documentId": "held", "data": {"title": "Held", "pages": 1}})),
        ("PATCH", format!("{documents}/b1"), json!({"data": {"title": "Changed"}})),
        ("PATCH", format!("{rows}/b1"), json!({"data": {"title": "Changed"}})),
        ("PUT", format!("{documents}/b1"), json!({"data": {"title": "Changed", "pages": 1}})),
        ("PUT", format!("{rows}/b1"), json!({"data": {"title": "Changed", "pages": 1}})),
        ("PUT", format!("{documents}/held"), json!({"data": {"title": "Held", "pages": 1}})),
        ("PATCH", format!("{documents}/b1/pages/increment"), json!({"value": 2})),
        ("PATCH", format!("{rows}/b1/pages/decrement"), json!({"value": 2})),
        ("DELETE", format!("{documents}/b1"), json!({})),
        ("DELETE", format!("{rows}/b1"), json!({})),
    ] {
        let name = format!("{engine:?} {method} {target}");
        {
            let mut other = other.driver_connection().lock().await;
            other.batch("START TRANSACTION").await.unwrap();
            other.batch(&format!("UPDATE {table} SET `_uid` = `_uid`")).await.unwrap();
        }
        wait_shortly(&opened).await;
        let answer = support::send_json(&platform, method, &target, &headers, Some(&body)).await;
        other.driver_connection().lock().await.batch("ROLLBACK").await.unwrap();
        assert_eq!((answer.status, answer.kind()), (503, "database_unavailable"), "{name}: {}", answer.raw);
        assert_eq!(stored().await, before, "{name}: something was stored");
        // The lock gone, the same request is served.
        if target.ends_with("crement") {
            let answer = support::send_json(&platform, method, &target, &headers, Some(&body)).await;
            assert_eq!(answer.status, 200, "{name}, repeated: {}", answer.raw);
            before = stored().await;
        }
    }
    server.delete(Some(SCHEMA)).await.unwrap();
    support::remove_databases(&test);
}

#[utopia_async::test]
async fn a_write_that_loses_a_lock_stores_nothing_on_mariadb() {
    check(Engine::MariaDb, 16306).await;
}

#[utopia_async::test]
async fn a_write_that_loses_a_lock_stores_nothing_on_mysql() {
    check(Engine::MySql, 16307).await;
}
