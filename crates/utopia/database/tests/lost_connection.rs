//! What a lost connection leaves in the log and gives its caller. A server that is not reachable
//! skips its test, except in CI's `database-crate` job, whose fixtures are always up.
#![cfg(all(feature = "postgres", feature = "mariadb"))]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use utopia_database::adapter::sql::driver::{Config, Connection, Driver};
use utopia_database::value::as_str;

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Log {
    /// The warnings about a lost connection since the last call.
    fn lost(&self) -> Vec<String> {
        let text = String::from_utf8(std::mem::take(&mut *self.0.lock().unwrap())).unwrap();
        text.lines().filter(|line| line.contains("Lost connection detected")).map(str::to_owned).collect()
    }
}

/// Without a host, which means `localhost`.
fn mysql(port: u16) -> Config {
    Config::mysql("", port).user("root").password("password")
}

async fn check(config: Config, code: (&str, Option<i64>), message: &str) {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let mut other = match Connection::connect(config.clone()).await {
        Ok(connection) => connection,
        Err(error) => {
            assert_ne!(std::env::var("GITHUB_JOB").as_deref(), Ok("database-crate"), "{}", error.message());
            eprintln!("skipping {config:?}: {}", error.message());
            return;
        }
    };
    let mut connection = Connection::connect(config.clone()).await.unwrap();
    let sleep = if config.driver == Driver::Postgres { "SELECT pg_sleep(5)" } else { "SELECT SLEEP(5)" };

    // Closed by the server while unused: the statement runs on a new connection.
    close(&mut connection, &mut other).await;
    connection.query("SELECT 1", &[]).await.unwrap();
    let lost = log.lost();
    assert_eq!(lost.len(), 1);
    assert!(!lost[0].contains("cause: Other") && !lost[0].contains("cause: Abandoned"), "{lost:?}");
    assert!(lost[0].ends_with(", host: localhost, idle: 1s)"), "{lost:?}");

    // Closed again after a statement that ran on a new connection: its own time isn't idle time.
    close(&mut connection, &mut other).await;
    let slow = if config.driver == Driver::Postgres {
        "SELECT pg_backend_pid()::text, pg_sleep(1.2)::text"
    } else {
        "SELECT CONNECTION_ID(), SLEEP(1.2)"
    };
    let rows = connection.query(slow, &[]).await.unwrap();
    kill(as_str(&rows.rows[0][0]).unwrap(), &mut other).await;
    utopia_async::sleep(Duration::from_millis(100)).await;
    connection.query("SELECT 1", &[]).await.unwrap();
    let lost = log.lost();
    assert_eq!(lost.len(), 2);
    assert!(lost[1].ends_with(", host: localhost, idle: 0s)"), "{lost:?}");

    // Closed inside a transaction: the caller gets the error it always got.
    connection.begin().await.unwrap();
    close(&mut connection, &mut other).await;
    let error = connection.query("SELECT 1", &[]).await.unwrap_err();
    assert_eq!((error.state(), error.driver_code()), (Some(code.0), code.1));
    assert_eq!(error.message(), message);
    assert_eq!(log.lost().len(), 1);
    connection.rollback().await.unwrap();

    // Closed because its caller stopped waiting (PostgreSQL's stays open).
    assert!(utopia_async::timeout(Duration::from_millis(1200), connection.query(sleep, &[])).await.is_err());
    if config.driver == Driver::Mysql {
        connection.query("SELECT 1", &[]).await.unwrap();
        let lost = log.lost();
        assert_eq!(lost.len(), 1);
        assert!(lost[0].contains("(cause: Abandoned, host: localhost, idle: 0s)"), "{lost:?}");

        // Then closed by the server again: the new connection has a cause of its own.
        close(&mut connection, &mut other).await;
        connection.query("SELECT 1", &[]).await.unwrap();
        let lost = log.lost();
        assert_eq!(lost.len(), 1);
        assert!(!lost[0].contains("Abandoned"), "{lost:?}");
    }
}

/// Has the server close `connection`, then leaves it unused for a second.
async fn close(connection: &mut Connection, other: &mut Connection) {
    let postgres = connection.driver() == Driver::Postgres;
    let own = if postgres { "SELECT pg_backend_pid()::text" } else { "SELECT CONNECTION_ID()" };
    let rows = connection.query(own, &[]).await.unwrap();
    kill(as_str(&rows.rows[0][0]).unwrap(), other).await;
    utopia_async::sleep(Duration::from_secs(1)).await;
}

/// Has the server close the connection `id`.
async fn kill(id: &str, other: &mut Connection) {
    let postgres = other.driver() == Driver::Postgres;
    let sql = if postgres { format!("SELECT pg_terminate_backend({id})") } else { format!("KILL {id}") };
    other.batch(&sql).await.unwrap();
}

/// The code and message of a MySQL connection that is gone.
const GONE: ((&str, Option<i64>), &str) =
    (("HY000", Some(2006)), "SQLSTATE[HY000]: General error: 2006 MySQL server has gone away");

#[utopia_async::test]
async fn a_lost_connection_names_its_cause_on_mariadb() {
    check(mysql(16306), GONE.0, GONE.1).await;
}

#[utopia_async::test]
async fn a_lost_connection_names_its_cause_on_mysql() {
    check(mysql(16307), GONE.0, GONE.1).await;
}

#[utopia_async::test]
async fn a_lost_connection_names_its_cause_on_postgres() {
    let config = Config::postgres("localhost", 16432).user("root").password("password");
    let message = "SQLSTATE[08006]: Connection failure: server closed the connection unexpectedly";
    check(config, ("08006", None), message).await;
}
