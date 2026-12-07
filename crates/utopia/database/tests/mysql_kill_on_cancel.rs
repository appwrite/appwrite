//! A MariaDB statement whose future is dropped before it ends is killed on the server with
//! `KILL QUERY` from another connection when the connection was opened with
//! `kill_on_cancel`, and left running without it.
//!
//! Needs the MariaDB `sql_find` uses (on 16306); skips when it is not up.

#![cfg(feature = "mariadb")]

use std::time::Duration;

use utopia_database::adapter::sql::driver::{Config, Connection};
use utopia_database::value::Value;

/// A statement that runs for tens of seconds and only stops when killed: `BENCHMARK` reads
/// nothing from the client, so a closed socket does not end it.
const SLOW: &str = "SELECT BENCHMARK(5000000000, MD5('shadow'))";

fn config() -> Config {
    Config::mysql("localhost", 16306).user("root").password("password")
}

async fn connect(config: Config) -> Option<Connection> {
    match Connection::connect(config).await {
        Ok(connection) => Some(connection),
        Err(error) => {
            eprintln!("skipping: {}", error.message());
            None
        }
    }
}

async fn connection_id(connection: &mut Connection) -> String {
    match &connection.query("SELECT CONNECTION_ID()", &[]).await.unwrap().rows[0][0] {
        Value::Str(id) => id.as_str().unwrap().to_owned(),
        other => panic!("{other:?}"),
    }
}

/// Whether connection `id` is running a statement, as another connection sees it.
async fn running(observer: &mut Connection, id: &str) -> bool {
    let sql = format!("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE ID = {id} AND COMMAND = 'Query'");
    let rows = observer.query(&sql, &[]).await.unwrap().rows;
    matches!(&rows[0][0], Value::Str(n) if n.as_str() == Some("1"))
}

/// Starts [`SLOW`] on a connection of `config` and drops it after 200 ms, as a cancelled
/// request drops its statement; the connection's id.
async fn cancel_slow(config: Config) -> Option<String> {
    let mut connection = connect(config).await?;
    let id = connection_id(&mut connection).await;
    let cancelled = utopia_async::timeout(Duration::from_millis(200), connection.query(SLOW, &[])).await;
    assert!(cancelled.is_err(), "the statement ended on its own");
    drop(connection);
    Some(id)
}

#[utopia_async::test]
async fn a_cancelled_statement_is_killed_with_kill_on_cancel() {
    let Some(mut observer) = connect(config()).await else { return };
    let Some(id) = cancel_slow(config().kill_on_cancel(true)).await else { return };
    for _ in 0..100 {
        if !running(&mut observer, &id).await {
            return;
        }
        utopia_async::sleep(Duration::from_millis(20)).await;
    }
    panic!("connection {id} still runs the cancelled statement");
}

#[utopia_async::test]
async fn a_cancelled_statement_runs_on_without_kill_on_cancel() {
    let Some(mut observer) = connect(config()).await else { return };
    let Some(id) = cancel_slow(config()).await else { return };
    utopia_async::sleep(Duration::from_millis(500)).await;
    let still = running(&mut observer, &id).await;
    let _ = observer.query(&format!("KILL {id}"), &[]).await;
    assert!(still, "without kill_on_cancel the statement was stopped: the default changed");
}
