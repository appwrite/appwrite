//! The SQL adapters' shared base: connection, transactions, statements.

#![cfg(feature = "sqlite")]

use std::sync::{Arc, Mutex};

use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::adapter::{Adapter, with_transaction};
use utopia_database::event::Event;
use utopia_database::hook::Transform;

async fn sqlite() -> Sql {
    let adapter = Sql::connect(Engine::Sqlite, utopia_database::adapter::sql::driver::Config::memory()).await.unwrap();
    adapter.set_database("db");
    adapter.set_namespace("ns");
    adapter
}

struct Recorder(Arc<Mutex<Vec<(Event, String)>>>);

impl Transform for Recorder {
    fn transform(&self, event: Event, query: String) -> utopia_database::Result<String> {
        self.0.lock().unwrap().push((event, query.clone()));
        Ok(query)
    }
}

#[utopia_async::test]
async fn sqlite_connection() {
    let adapter = sqlite().await;
    assert!(utopia_database::adapter::Connection::ping(&adapter).await.unwrap());
    assert!(adapter.create("db").await.unwrap());
    assert!(!adapter.exists("db").await.unwrap());
    assert!(!adapter.collection_exists("db", "users").await.unwrap());
    assert_eq!(utopia_database::adapter::Connection::hostname(&adapter).await.unwrap(), "");
}

#[utopia_async::test]
async fn sqlite_transactions_nest_as_savepoints() {
    let adapter = sqlite().await;
    let statements = Arc::new(Mutex::new(Vec::new()));
    adapter.add_transform("rec", Arc::new(Recorder(statements.clone())));
    adapter.set_metadata("request", "abc".into());
    let value =
        with_transaction(&adapter, || async { with_transaction(&adapter, || async { Ok(7) }).await }).await.unwrap();
    assert_eq!(value, 7);
    assert!(!adapter.in_transaction());
    assert!(!adapter.commit_transaction().await.unwrap());
    // Transaction statements carry no event, so transforms do not see them.
    assert!(statements.lock().unwrap().is_empty());
}

#[utopia_async::test]
async fn statements_carry_metadata_comments() {
    let adapter = sqlite().await;
    let statements = Arc::new(Mutex::new(Vec::new()));
    adapter.add_transform("rec", Arc::new(Recorder(statements.clone())));
    adapter.set_metadata("request", "a*/b".into());
    adapter.collection_exists("db", "users").await.unwrap();
    let recorded = statements.lock().unwrap().clone();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].0, Event::CollectionRead);
    assert_eq!(
        recorded[0].1,
        "/* request: a* /b */\n\n\t\t\tSELECT name FROM sqlite_master\n\t\t\tWHERE type='table' AND name = :table\n\t\t"
    );
}

/// The compat servers: (engine, DSN).
const SERVERS: [(Engine, &str); 3] = [
    (Engine::Postgres, "postgres://root@localhost:16432/root"),
    (Engine::MariaDb, "mysql://root@localhost:16306"),
    (Engine::MySql, "mysql://root@localhost:16307"),
];

async fn server(engine: Engine, url: &str) -> Option<Sql> {
    let config = utopia_database::adapter::sql::driver::Config::from_url(url).unwrap().password("password");
    match Sql::connect(engine, config).await {
        Ok(adapter) => Some(adapter),
        Err(e) => {
            eprintln!("skipping {engine:?}: {}", e.message());
            None
        }
    }
}

#[utopia_async::test]
async fn servers_create_rename_and_delete_databases() {
    for (engine, url) in SERVERS {
        let Some(adapter) = server(engine, url).await else { continue };
        let name = format!("l3a_db_{}", std::process::id());
        let renamed = format!("{name}_r");
        let _ = adapter.delete(&name).await;
        let _ = adapter.delete(&renamed).await;
        assert!(adapter.create(&name).await.unwrap(), "{engine:?}");
        assert!(adapter.exists(&name).await.unwrap(), "{engine:?}");
        assert!(adapter.create(&name).await.unwrap(), "{engine:?} creating twice");
        assert!(adapter.update(&name, &renamed).await.unwrap(), "{engine:?}");
        assert!(!adapter.exists(&name).await.unwrap(), "{engine:?}");
        assert!(adapter.exists(&renamed).await.unwrap(), "{engine:?}");
        let missing = adapter.update(&name, &renamed).await.unwrap_err();
        assert_eq!(missing.message(), "Database not found");
        assert!(adapter.delete(&renamed).await.unwrap(), "{engine:?}");
        assert!(!utopia_database::adapter::Connection::id(&adapter).await.unwrap().is_empty());
        assert_eq!(utopia_database::adapter::Connection::hostname(&adapter).await.unwrap(), "localhost");
    }
}

#[utopia_async::test]
async fn servers_nest_transactions() {
    for (engine, url) in SERVERS {
        let Some(adapter) = server(engine, url).await else { continue };
        let value = with_transaction(&adapter, || async {
            assert!(adapter.in_transaction());
            let inner: utopia_database::Result<i64> =
                with_transaction(&adapter, || async { Err(utopia_database::Error::query("inner")) }).await;
            assert_eq!(inner.unwrap_err().message(), "inner");
            Ok(3)
        })
        .await
        .unwrap();
        assert_eq!(value, 3, "{engine:?}");
        assert!(!adapter.in_transaction());
        assert!(!adapter.driver_connection().lock().await.in_transaction(), "{engine:?}");
    }
}

/// A statement that loses its connection outside a transaction reconnects
/// and runs again; inside one, it fails, and the connection refuses every
/// statement until the caller rolls the lost transaction back
/// (`Utopia\Database\PDO`).
#[utopia_async::test]
async fn servers_recover_a_lost_connection() {
    use utopia_database::adapter::sql::driver::{Config, Connection, LOST_TRANSACTION};
    for (engine, url) in SERVERS {
        let config = Config::from_url(url).unwrap().password("password");
        let Ok(mut victim) = Connection::connect(config.clone()).await else { continue };
        let mut killer = Connection::connect(config).await.unwrap();
        let mut lose = async |victim: &mut Connection| {
            let id = if engine == Engine::Postgres { "SELECT pg_backend_pid()" } else { "SELECT CONNECTION_ID()" };
            let rows = victim.query(id, &[]).await.unwrap();
            let id = utopia_database::value::to_text(&rows.rows[0][0]);
            let kill = if engine == Engine::Postgres {
                format!("SELECT pg_terminate_backend({id})")
            } else {
                format!("KILL {id}")
            };
            killer.batch(&kill).await.unwrap();
        };

        lose(&mut victim).await;
        let rows = victim.query("SELECT 1 AS one", &[]).await.unwrap();
        assert_eq!(utopia_database::value::to_text(&rows.rows[0][0]), "1", "{engine:?}");

        victim.begin().await.unwrap();
        lose(&mut victim).await;
        let lost = victim.query("SELECT 1 AS one", &[]).await.unwrap_err();
        assert!(utopia_database::connection::is_lost(&lost), "{engine:?}: {}", lost.message());
        assert!(victim.in_transaction(), "{engine:?}");
        let refused = victim.query("SELECT 1 AS one", &[]).await.unwrap_err();
        assert_eq!(refused.message(), LOST_TRANSACTION, "{engine:?}");
        victim.rollback().await.unwrap();
        assert!(!victim.in_transaction(), "{engine:?}");
        assert!(victim.query("SELECT 1 AS one", &[]).await.is_ok(), "{engine:?}");
    }
}
