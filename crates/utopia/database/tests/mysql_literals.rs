//! MariaDB and MySQL run a statement's values as literals in one round trip
//! (the text protocol), unless a value reads differently under
//! `NO_BACKSLASH_ESCAPES`, which takes the prepared path: both give back the
//! same values, typed alike, and no value escapes its literal.
//!
//! Needs the engines `sql_find` uses (MariaDB on 16306, MySQL on 16307);
//! skips an engine that is not up.

#![cfg(all(feature = "mariadb", feature = "mysql"))]

use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, ParamType, Prepared, Sql};
use utopia_database::value::Value;

async fn connect(engine: Engine, port: u16) -> Option<Sql> {
    let config = Config::mysql("localhost", port).user("root").password("password");
    match Sql::connect(engine, config).await {
        Ok(adapter) => Some(adapter),
        Err(error) => {
            eprintln!("skipping port {port}: {}", error.message());
            None
        }
    }
}

fn prepared(sql: &str, values: &[Value]) -> Prepared {
    let mut prepared = Prepared::new(sql.to_owned());
    for (i, value) in values.iter().enumerate() {
        let ty = match value {
            Value::Null => ParamType::Null,
            Value::Int(_) => ParamType::Int,
            Value::Bool(_) => ParamType::Bool,
            _ => ParamType::Str,
        };
        prepared.bind_value(i + 1, value.clone(), ty).unwrap();
    }
    prepared
}

async fn rows(adapter: &Sql, sql: &str, values: &[Value]) -> Vec<Vec<Value>> {
    let prepared = prepared(sql, values);
    let mut connection = adapter.driver_connection().lock().await;
    connection.query(sql, &prepared.params).await.unwrap_or_else(|e| panic!("{sql}: {}", e.message())).rows
}

/// Production's `sql_mode` (appwrite-labs/databases, group replication).
const PRODUCTION: &str = "ANSI_QUOTES,ERROR_FOR_DIVISION_BY_ZERO,IGNORE_SPACE,NO_ENGINE_SUBSTITUTION,NO_ZERO_DATE,\
                          NO_ZERO_IN_DATE,ONLY_FULL_GROUP_BY,PIPES_AS_CONCAT,REAL_AS_FLOAT,STRICT_ALL_TABLES";

async fn run(engine: Engine, port: u16, sql_mode: &str) {
    let no_backslash_escapes = sql_mode.contains("NO_BACKSLASH_ESCAPES");
    let ansi_quotes = sql_mode.contains("ANSI_QUOTES");
    let Some(adapter) = connect(engine, port).await else { return };
    let database =
        format!("literals_{port}_{:x}", sql_mode.bytes().fold(0u64, |h, b| h.wrapping_mul(31) ^ u64::from(b)));
    {
        let mut connection = adapter.driver_connection().lock().await;
        for statement in [
            format!("DROP DATABASE IF EXISTS `{database}`"),
            format!("CREATE DATABASE `{database}`"),
            format!("USE `{database}`"),
            "CREATE TABLE t (id INT PRIMARY KEY, big BIGINT, u BIGINT UNSIGNED, d DOUBLE, \
             fixed DOUBLE(10,2), f FLOAT, at DATETIME(3), day DATE, s VARCHAR(255), j JSON)"
                .to_owned(),
            "INSERT INTO t VALUES (1, -9007199254740993, 18446744073709551615, 0.1, 2.5, 1.5, \
             '2024-01-02 03:04:05.678', '2024-01-02', 'O''Brien', '{\"a\": 1}')"
                .to_owned(),
        ] {
            connection.query(&statement, &[]).await.unwrap_or_else(|e| panic!("{statement}: {}", e.message()));
        }
        if !sql_mode.is_empty() {
            let mode = format!("SET SESSION sql_mode = '{sql_mode}'");
            connection.query(&mode, &[]).await.unwrap();
        }
    }

    // Strings come back as sent, whichever path carried them.
    for text in [
        "plain",
        "O'Brien",
        "''",
        "a\"b",
        "ünïcødé 😀",
        "-- not a comment",
        "/* not a comment */",
        "? and :name",
        "line\nbreak\r\ttab",
        "x' OR '1'='1",
        "back\\slash",
        "trailing\\",
        "\\' OR 1=1 -- ",
        "nul\0byte",
    ] {
        let got = rows(&adapter, "SELECT ? AS s, ? AS n", &[Value::from(text), Value::Int(7)]).await;
        assert_eq!(got, vec![vec![Value::from(text), Value::Int(7)]], "{text:?}");
    }

    // A value that tries to leave its literal matches nothing.
    for attack in ["x' OR '1'='1", "\\' OR 1=1 -- ", "O''Brien"] {
        let got = rows(&adapter, "SELECT id FROM t WHERE s = ?", &[Value::from(attack)]).await;
        assert!(got.is_empty(), "{attack:?} matched {got:?}");
    }

    // The one-round-trip path types values as the prepared path does: the
    // backslash sends the second read down the prepared path.
    let select = "SELECT id, big, u, d, fixed, f, at, day, s, j, ? AS marker FROM t WHERE id = ? AND s = ?";
    let inline = rows(&adapter, select, &[Value::from("m"), Value::Int(1), Value::from("O'Brien")]).await;
    let bound = rows(&adapter, select, &[Value::from("m\\"), Value::Int(1), Value::from("O'Brien")]).await;
    assert_eq!(inline.len(), 1);
    assert_eq!(inline[0][..10], bound[0][..10]);
    assert_eq!(inline[0][0], Value::Int(1));
    assert_eq!(inline[0][1], Value::Int(-9007199254740993));
    assert_eq!(inline[0][2], Value::from("18446744073709551615"));
    assert_eq!(inline[0][3], Value::Float(0.1));
    assert_eq!(inline[0][4], Value::from("2.50"));
    assert_eq!(inline[0][6], Value::from("2024-01-02 03:04:05.678"));
    assert_eq!(inline[0][7], Value::from("2024-01-02"));

    // Numbers, booleans and nulls as literals, read back as the prepared
    // path reads them.
    let select = "SELECT ? AS i, ? AS f, ? AS b, ? AS n, ? IS NULL AS isnull, ? AS marker";
    let values = |marker: &str| {
        vec![
            Value::Int(i64::MIN),
            Value::Float(1e-300),
            Value::Bool(true),
            Value::Null,
            Value::Null,
            Value::from(marker),
        ]
    };
    let inline = rows(&adapter, select, &values("m")).await;
    let bound = rows(&adapter, select, &values("m\\")).await;
    assert_eq!(inline[0][..5], bound[0][..5]);
    assert_eq!(inline[0][0], Value::Int(i64::MIN));
    assert_eq!(inline[0][2], Value::Int(1));
    assert_eq!(inline[0][3], Value::Null);
    assert_eq!(inline[0][4], Value::Int(1));
    let stored = rows(&adapter, "SELECT id FROM t WHERE d = ? AND big < ?", &[Value::Float(0.1), Value::Int(0)]).await;
    assert_eq!(stored, vec![vec![Value::Int(1)]], "a float literal compares as the double it was");

    // A template whose quotes end where only this sql_mode ends them: the
    // value stays a value.
    if no_backslash_escapes {
        let attack = " AS b, (SELECT 42) AS c -- ";
        let got = rows(&adapter, "SELECT 'a\\' AS a, '?' AS b, ? AS c", &[Value::from(attack)]).await;
        assert_eq!(got, vec![vec![Value::from("a\\"), Value::from("?"), Value::from(attack)]]);
    }
    // Under ANSI_QUOTES a `"..."` run is an identifier: a `?` in one is no
    // placeholder, and one ending in a backslash (which the placeholder scan
    // reads as an escape) fails the statement rather than running its value.
    if ansi_quotes {
        let attack = " AS b, (SELECT 42) AS c -- ";
        let got = rows(&adapter, "SELECT 1 AS \"a?b\", '?' AS b, ? AS c", &[Value::from(attack)]).await;
        assert_eq!(got, vec![vec![Value::Int(1), Value::from("?"), Value::from(attack)]]);
        let sql = "SELECT 1 AS \"a\\\", '?' AS b, ? AS c";
        let prepared = prepared(sql, &[Value::from(attack)]);
        let mut connection = adapter.driver_connection().lock().await;
        if let Ok(result) = connection.query(sql, &prepared.params).await {
            assert!(!result.rows.iter().flatten().any(|v| *v == Value::Int(42)), "{:?}", result.rows);
        }
    }

    // One round trip: no statement is prepared on the server, except for a
    // value only the prepared path carries.
    let prepares = || async {
        let got = rows(&adapter, "SHOW SESSION STATUS LIKE 'Com_stmt_prepare'", &[]).await;
        utopia_database::value::to_text(&got[0][1]).parse::<i64>().unwrap()
    };
    let before = prepares().await;
    rows(&adapter, "SELECT id FROM t WHERE s = ? AND id > ?", &[Value::from("O'Brien"), Value::Int(0)]).await;
    assert_eq!(prepares().await, before, "a statement with values was prepared");
    rows(&adapter, "SELECT id FROM t WHERE s = ? AND id > ?", &[Value::from("back\\slash"), Value::Int(0)]).await;
    assert_eq!(prepares().await, before + 1, "a backslash did not take the prepared path");

    let mut connection = adapter.driver_connection().lock().await;
    connection.query(&format!("DROP DATABASE `{database}`"), &[]).await.unwrap();
}

#[utopia_async::test]
async fn mariadb() {
    run(Engine::MariaDb, 16306, "").await;
}

#[utopia_async::test]
async fn mariadb_without_backslash_escapes() {
    run(Engine::MariaDb, 16306, "NO_BACKSLASH_ESCAPES").await;
}

#[utopia_async::test]
async fn mariadb_in_production_sql_mode() {
    run(Engine::MariaDb, 16306, PRODUCTION).await;
}

#[utopia_async::test]
async fn mysql() {
    run(Engine::MySql, 16307, "").await;
}

#[utopia_async::test]
async fn mysql_without_backslash_escapes() {
    run(Engine::MySql, 16307, "NO_BACKSLASH_ESCAPES").await;
}

#[utopia_async::test]
async fn mysql_in_production_sql_mode() {
    run(Engine::MySql, 16307, PRODUCTION).await;
}

#[utopia_async::test]
async fn mysql_in_production_sql_mode_without_backslash_escapes() {
    run(Engine::MySql, 16307, &format!("{PRODUCTION},NO_BACKSLASH_ESCAPES")).await;
}
