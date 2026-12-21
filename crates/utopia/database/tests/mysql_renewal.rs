//! A MariaDB connection that read a large row is renewed in the background:
//! once the new connection is open, the next statement outside a
//! transaction runs on it, with the session replayed, and the old one is
//! closed. Another large row soon after keeps the new connection.
//!
//! Needs the MariaDB `sql_find` uses (on 16306); skips when it is not up.

#![cfg(feature = "mariadb")]

use std::time::Duration;

use utopia_database::adapter::sql::driver::{Config, Connection};
use utopia_database::value::Value;

const LARGE: &str = "SELECT REPEAT('x', 1048576)";

async fn connect() -> Option<Connection> {
    let config = Config::mysql("localhost", 16306).user("root").password("password");
    match Connection::connect(config).await {
        Ok(connection) => Some(connection),
        Err(error) => {
            eprintln!("skipping: {}", error.message());
            None
        }
    }
}

async fn select(connection: &mut Connection, sql: &str) -> Value {
    connection.query(sql, &[]).await.unwrap().rows[0][0].clone()
}

async fn connection_id(connection: &mut Connection) -> Value {
    select(connection, "SELECT CONNECTION_ID()").await
}

/// The connection id once it differs from `old`, polling for up to 5 seconds.
async fn renewed_from(connection: &mut Connection, old: &Value) -> Value {
    for _ in 0..250 {
        let id = connection_id(connection).await;
        if id != *old {
            return id;
        }
        utopia_async::sleep(Duration::from_millis(20)).await;
    }
    panic!("the connection was not renewed");
}

#[utopia_async::test]
async fn a_connection_that_read_a_large_row_is_renewed_with_its_session() {
    let Some(mut connection) = connect().await else { return };
    connection.configure("timeout", "SET max_statement_time = 5.000000").await.unwrap();
    let first = connection_id(&mut connection).await;
    connection.query("SELECT REPEAT('x', 1024)", &[]).await.unwrap();
    utopia_async::sleep(Duration::from_millis(200)).await;
    assert_eq!(connection_id(&mut connection).await, first, "a small row renewed the connection");

    connection.query(LARGE, &[]).await.unwrap();
    let renewed = renewed_from(&mut connection, &first).await;
    assert_eq!(select(&mut connection, "SELECT @@max_statement_time").await, Value::from("5.000000"));

    connection.query(LARGE, &[]).await.unwrap();
    utopia_async::sleep(Duration::from_millis(200)).await;
    assert_eq!(connection_id(&mut connection).await, renewed, "renewed again within the interval");
}

#[utopia_async::test]
async fn a_transaction_keeps_its_connection_until_it_ends() {
    let Some(mut connection) = connect().await else { return };
    let first = connection_id(&mut connection).await;
    connection.begin().await.unwrap();
    connection.query(LARGE, &[]).await.unwrap();
    utopia_async::sleep(Duration::from_millis(200)).await;
    assert_eq!(connection_id(&mut connection).await, first);
    assert!(connection.in_transaction());
    connection.commit().await.unwrap();
    renewed_from(&mut connection, &first).await;
}

#[utopia_async::test]
async fn a_large_row_of_a_later_result_renews_the_connection() {
    let Some(mut connection) = connect().await else { return };
    let first = connection_id(&mut connection).await;
    connection.batch("SELECT 1; SELECT REPEAT('x', 1048576)").await.unwrap();
    renewed_from(&mut connection, &first).await;
}
