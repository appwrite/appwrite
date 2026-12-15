//! The SQLite adapter's `REGEXP` (`Adapter/SQLite.php`
//! `registerUserFunctions()`), and the doubles it reads.

#![cfg(feature = "sqlite")]

use utopia_database::adapter::sql::driver::{Config, Connection};
use utopia_database::adapter::sql::{Engine, Sql};

const QUERY: &str = "SELECT 'abc' REGEXP '^a'";

#[utopia_async::test]
async fn a_connection_without_the_function_has_no_regexp() {
    let mut connection = Connection::connect(Config::memory()).await.unwrap();
    let Err(error) = connection.query(QUERY, &[]).await else { panic!("REGEXP is not registered") };
    assert!(error.message().contains("no such function: REGEXP"), "{}", error.message());
}

#[utopia_async::test]
async fn a_connection_registers_regexp() {
    let mut connection = Connection::connect(Config::memory()).await.unwrap();
    assert!(connection.register_regexp());
    assert!(connection.query(QUERY, &[]).await.is_ok());
}

/// PHP 8.3.6 Adapter/SQLite.php:278-280: a pattern that does not compile
/// fails the statement as an invalid query; one that compiles matches as
/// before.
#[utopia_async::test]
async fn a_pattern_that_does_not_compile_is_an_invalid_query() {
    let mut connection = Connection::connect(Config::memory()).await.unwrap();
    assert!(connection.register_regexp());
    let Err(error) = connection.query("SELECT 'abc' REGEXP '(('", &[]).await else { panic!("the pattern compiled") };
    assert_eq!((error.kind(), error.message()), (utopia_database::Kind::Query, "Invalid regular expression"));
    assert!(connection.query(QUERY, &[]).await.is_ok());
}

/// PHP 8.3.6 Adapter/SQL.php:249-261 (`fetchExactly()`): a double reads as
/// the round-trip digits.
#[utopia_async::test]
async fn a_double_reads_as_its_round_trip_digits() {
    let adapter = Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap();
    let rows = adapter.select("SELECT 0.1 + 0.2 AS a, 7 AS b").await.unwrap();
    let mut values = rows[0].values();
    assert_eq!(values.next().unwrap().to_php_string().unwrap().as_bytes(), b"0.30000000000000004");
    assert_eq!(values.next().unwrap().to_php_string().unwrap().as_bytes(), b"7");
}
