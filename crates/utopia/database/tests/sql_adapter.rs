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

/// A MariaDB/MySQL statement whose caller stops waiting (a shadow request the API left)
/// closes its connection: the next statement runs at once on a new one and reads its own
/// result, not the abandoned statement's rows or error after waiting for it to finish.
#[utopia_async::test]
async fn servers_close_a_connection_whose_statement_was_abandoned() {
    use std::time::{Duration, Instant};
    use utopia_database::adapter::sql::driver::{Config, Connection};
    for (engine, url) in SERVERS {
        if engine == Engine::Postgres {
            continue;
        }
        let config = Config::from_url(url).unwrap().password("password");
        let Ok(mut connection) = Connection::connect(config).await else { continue };
        let abandoned =
            utopia_async::timeout(Duration::from_millis(200), connection.query("SELECT SLEEP(3) AS slept", &[])).await;
        assert!(abandoned.is_err(), "{engine:?}: the sleep outlived the caller's wait");

        let started = Instant::now();
        let rows = connection.query("SELECT 2 AS two", &[]).await.unwrap();
        assert_eq!(rows.columns, ["two"], "{engine:?}: the next statement read the abandoned one's result");
        assert_eq!(utopia_database::value::to_text(&rows.rows[0][0]), "2", "{engine:?}");
        assert!(started.elapsed() < Duration::from_secs(1), "{engine:?}: waited {:?}", started.elapsed());

        // In a transaction the abandoned statement's transaction is lost with its connection.
        connection.begin().await.unwrap();
        let abandoned =
            utopia_async::timeout(Duration::from_millis(200), connection.query("SELECT SLEEP(3) AS slept", &[])).await;
        assert!(abandoned.is_err(), "{engine:?}");
        let lost = connection.query("SELECT 2 AS two", &[]).await.unwrap_err();
        assert!(utopia_database::connection::is_lost(&lost), "{engine:?}: {}", lost.message());
        connection.rollback().await.unwrap();
        assert!(connection.query("SELECT 2 AS two", &[]).await.is_ok(), "{engine:?}");
    }
}

/// Cloud's rewrite of one tenant's `startsWith('wamid', 'model-call:...')` + `limit(1)`:
/// an order on `timestamp` ahead of the `_id` tie break.
struct OrderModelCalls;

#[async_trait::async_trait]
impl utopia_database::hook::Queries for OrderModelCalls {
    async fn rewrite(
        &self,
        _event: Event,
        _collection: &utopia_database::Collection,
        mut queries: Vec<utopia_database::Query>,
    ) -> utopia_database::Result<Vec<utopia_database::Query>> {
        queries.push(utopia_database::Query::order_asc("timestamp", None));
        Ok(queries)
    }
}

/// The plan MariaDB and MySQL pick for a tenant's `startsWith` + `limit(1)` read on shared
/// tables whose matches are its newest rows. As written, the default `ORDER BY _id` makes the
/// server walk the tenant's rows in `_id` order (the `_tenant_id` index, or the primary key)
/// and test the `LIKE` on each; ordered on `timestamp` first, as Cloud's PHP rewrites it, the
/// server ranges the `wamid` index and sorts the few matches.
#[utopia_async::test]
async fn servers_plan_a_tenants_prefix_lookup_on_its_index_once_ordered() {
    use utopia_database::adapter::sql::driver::{Config, Connection, Param};
    use utopia_database::database::Hook;
    use utopia_database::{Attribute, Authorization, Collection, Database, Index, PermissionType, Query, Value};
    const TENANT: i64 = 7;
    for (engine, url) in SERVERS {
        if engine == Engine::Postgres {
            continue;
        }
        let config = Config::from_url(url).unwrap().password("password");
        let Ok(adapter) = Sql::connect(engine, config.clone()).await else { continue };
        let schema = format!("l3a_plan_{}", std::process::id());
        let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
        let database = Database::new(Arc::new(adapter), cache);
        let authorization = Authorization::new(true);
        authorization.disable();
        database.set_authorization(Arc::new(authorization));
        database.set_database(&schema).set_namespace("plan");
        database.set_shared_tables(true).set_tenant(Value::Int(TENANT));
        let _ = database.delete(None).await;
        database.create(None).await.unwrap();
        let messages = Collection::create(
            "messages",
            "messages",
            vec![Attribute::string("wamid", 255), Attribute::integer("timestamp")],
            vec![Index::key("wamid", ["wamid"], vec![None], vec![None]).unwrap()],
            Some(vec!["read(\"any\")".to_owned()]),
            false,
            Default::default(),
        )
        .unwrap();
        database.create_collection(messages).await.unwrap();

        // 100,000 rows of the tenant, the last 1,000 of them model calls.
        let mut seed = Connection::connect(config.clone().database(&schema)).await.unwrap();
        let digits = "(SELECT 0 d UNION ALL SELECT 1 UNION ALL SELECT 2 UNION ALL SELECT 3 UNION ALL SELECT 4 \
                      UNION ALL SELECT 5 UNION ALL SELECT 6 UNION ALL SELECT 7 UNION ALL SELECT 8 UNION ALL SELECT 9)";
        seed.batch(&format!(
            "INSERT INTO `plan_messages` (`_uid`, `_createdAt`, `_updatedAt`, `_permissions`, `wamid`, `timestamp`, `_tenant`) \
             SELECT CONCAT('m', n), NOW(3), NOW(3), '[]', \
                    IF(n >= 99000, CONCAT('model-call:', n), CONCAT('wamid.', n)), 100000 - n, {TENANT} \
             FROM (SELECT a.d + 10 * b.d + 100 * c.d + 1000 * e.d + 10000 * f.d AS n \
                   FROM {digits} a, {digits} b, {digits} c, {digits} e, {digits} f) seq"
        ))
        .await
        .unwrap();
        seed.batch("ANALYZE TABLE `plan_messages`").await.unwrap();

        let statements = Arc::new(Mutex::new(Vec::new()));
        database.adapter().add_transform("rec", Arc::new(Recorder(statements.clone())));
        let lookup = || vec![Query::starts_with("wamid", "model-call:"), Query::limit(1)];
        let mut plans = Vec::new();
        for hooked in [false, true] {
            if hooked {
                database.add_hook(Hook::queries(Arc::new(OrderModelCalls))).unwrap();
            }
            statements.lock().unwrap().clear();
            let found = database.find("messages", lookup(), PermissionType::Read).await.unwrap();
            assert_eq!(found.len(), 1, "{engine:?}");
            let sql = statements
                .lock()
                .unwrap()
                .iter()
                .find(|(event, sql)| *event == Event::DocumentFind && sql.contains("`plan_messages`"))
                .map(|(_, sql)| sql[sql.find("SELECT").unwrap()..].to_owned())
                .unwrap();
            let order = if hooked { "ORDER BY `timestamp` ASC, `_id` ASC" } else { "ORDER BY `_id` ASC" };
            assert!(
                sql.contains("WHERE `wamid` LIKE ? ESCAPE '!' AND `table_main`._tenant IN (?)"),
                "{engine:?}: {sql}"
            );
            assert!(sql.ends_with(&format!("{order} LIMIT ? OFFSET ?")), "{engine:?}: {sql}");
            let params: Vec<(Param, Value)> =
                [Value::from("model-call:%"), Value::Int(TENANT), Value::Int(1), Value::Int(0)]
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| (Param::from(i + 1), v))
                    .collect();
            let explain = seed.query(&format!("EXPLAIN {sql}"), &params).await.unwrap();
            let key = explain.columns.iter().position(|c| c == "key").unwrap();
            plans.push(utopia_database::value::to_text(&explain.rows[0][key]));
        }
        assert_ne!(plans[0], "wamid", "{engine:?}: as written, the server walks the tenant in _id order");
        assert_eq!(plans[1], "wamid", "{engine:?}: ordered on timestamp, the server ranges the wamid index");
        database.delete(None).await.unwrap();
    }
}
