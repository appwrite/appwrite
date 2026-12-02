//! MariaDB and MySQL over `mysql_async`.
//!
//! A statement with values is prepared on the server and executed with
//! them bound (the binary protocol; `mysql_async` caches the prepared
//! statements of the connection). A statement without values runs over the
//! text protocol, so a script of several queries runs whole: its first
//! result is returned and any query's failure fails it.
//!
//! Values a prepared statement fetches keep their types: integers, floats
//! and doubles as numbers, dates and times as the text the server writes
//! them in (`2024-01-02 03:04:05.678`, at the column's fractional digits),
//! everything else (strings, decimals, JSON, geometries) as bytes. Over the
//! text protocol the server sends every value as its text, and so they come.

use mysql_async::consts::ColumnType;
use mysql_async::prelude::Queryable;
use mysql_async::{BinaryProtocol, Column, Conn as Connection, OptsBuilder, Params, QueryResult, TextProtocol};

use super::{Config, Rows, connect_error, error};
use crate::error::{Error, Result};
use crate::value::{Str, Value};

/// `SERVER_STATUS_IN_TRANS`.
const SERVER_STATUS_IN_TRANS: u16 = 0x0001;

/// How many prepared statements a connection keeps.
const STATEMENT_CACHE: usize = 128;

/// One connection.
pub(crate) struct Conn {
    conn: Option<Connection>,
    /// The server status of the last result.
    status: u16,
    /// The id the last statement's insert generated.
    last_insert_id: u64,
}

impl Conn {
    /// Connects over TCP with utf8mb4, the configured database selected.
    pub(crate) async fn connect(config: &Config) -> Result<Conn> {
        let host = if config.host.is_empty() { "localhost".to_owned() } else { config.host.clone() };
        let opts = OptsBuilder::default()
            .ip_or_hostname(host)
            .tcp_port(config.port.unwrap_or(3306))
            .user(config.user.clone())
            .pass(config.password.clone())
            .db_name(config.database.clone().filter(|d| !d.is_empty()))
            .prefer_socket(false)
            .stmt_cache_size(STATEMENT_CACHE)
            .max_allowed_packet(Some(1 << 30))
            .wait_timeout(Some(28800));
        let conn = match utopia_async::timeout(config.timeout, Connection::new(opts)).await {
            Ok(Ok(conn)) => conn,
            Ok(Err(e)) => return Err(connection_error(&e)),
            Err(_) => return Err(connect_error("HY000", 2002, "Connection timed out")),
        };
        Ok(Conn { conn: Some(conn), status: 0, last_insert_id: 0 })
    }

    /// Whether the server reported an open transaction with its last result.
    pub(crate) fn in_transaction(&self) -> bool {
        self.status & SERVER_STATUS_IN_TRANS != 0
    }

    /// The id the last statement's insert generated (0 for none).
    pub(crate) fn last_insert_id(&self) -> u64 {
        self.last_insert_id
    }

    /// One statement: prepared with its values, or run as text without.
    pub(crate) async fn query(&mut self, sql: &str, values: Vec<Value>) -> Result<Rows> {
        let Some(conn) = self.conn.as_mut() else { return Err(gone()) };
        let outcome = if values.is_empty() {
            match conn.query_iter(sql).await {
                Ok(result) => read::<TextProtocol>(result).await,
                Err(e) => Err(error_of(e)),
            }
        } else {
            let params = Params::Positional(values.into_iter().map(bind).collect());
            match conn.exec_iter(sql, params).await {
                Ok(result) => read::<BinaryProtocol>(result).await,
                Err(e) => Err(error_of(e)),
            }
        };
        self.settle();
        let rows = outcome?;
        self.last_insert_id = rows.last_insert_id;
        Ok(rows)
    }

    /// Statements without values, as text: the first one's changed rows.
    pub(crate) async fn batch(&mut self, sql: &str) -> Result<u64> {
        self.query(sql, Vec::new()).await.map(|rows| rows.affected)
    }

    /// Keeps the server status of the last result and forgets a connection
    /// the last error closed (whose last status stays: a transaction it held
    /// is lost, not closed).
    fn settle(&mut self) {
        if let Some(ok) = self.conn.as_ref().and_then(Connection::last_ok_packet) {
            self.status = ok.status_flags().bits();
        }
        if self.conn.as_ref().is_some_and(Connection::is_disconnected) {
            self.conn = None;
        }
    }

    /// Closes the connection.
    pub(crate) async fn close(self) {
        if let Some(conn) = self.conn {
            let _ = conn.disconnect().await;
        }
    }
}

/// Reads every result of a statement: the first one's rows; the failure of
/// any query fails it.
async fn read<P: mysql_async::prelude::Protocol>(mut result: QueryResult<'_, '_, P>) -> Result<Rows> {
    let mut first: Option<Rows> = None;
    loop {
        let affected = result.affected_rows();
        let insert_id = result.last_insert_id().unwrap_or(0);
        let columns = result.columns().unwrap_or_else(|| Vec::new().into());
        let mut rows = Vec::new();
        loop {
            match result.next().await {
                Ok(Some(row)) => {
                    if first.is_none() {
                        rows.push(
                            row.unwrap_raw()
                                .into_iter()
                                .zip(columns.iter())
                                .map(|(v, c)| fetch(v.unwrap_or(mysql_async::Value::NULL), c))
                                .collect(),
                        );
                    }
                }
                Ok(None) => break,
                Err(e) => return Err(error_of(e)),
            }
        }
        if first.is_none() {
            let has_rows = !columns.is_empty();
            first = Some(Rows {
                columns: columns.iter().map(|c| c.name_str().into_owned()).collect(),
                affected: if has_rows { rows.len() as u64 } else { affected },
                last_insert_id: if has_rows { 0 } else { insert_id },
                rows,
            });
        }
        if result.columns().is_none() {
            // No further result: a query failing after the last one leaves
            // its error on the connection.
            if let Err(e) = result.next().await {
                return Err(error_of(e));
            }
            break;
        }
    }
    Ok(first.unwrap_or_default())
}

/// `CR_SERVER_GONE_ERROR`.
fn gone() -> Error {
    error("HY000", Some(2006), "MySQL server has gone away")
}

/// The error of a failed statement: the server's SQLSTATE, number and
/// message; a lost connection is `2006 MySQL server has gone away`.
fn error_of(e: mysql_async::Error) -> Error {
    match e {
        mysql_async::Error::Server(s) => error(&s.state, Some(i64::from(s.code)), &s.message),
        mysql_async::Error::Io(_) | mysql_async::Error::Driver(_) => gone(),
        other => error("HY000", Some(2000), &other.to_string()),
    }
}

/// The error of a failed connection: `SQLSTATE[HY000] [code] ...`.
fn connection_error(e: &mysql_async::Error) -> Error {
    match e {
        mysql_async::Error::Server(s) => connect_error("HY000", i64::from(s.code), &s.message),
        mysql_async::Error::Io(mysql_async::IoError::Io(io)) if io.kind() == std::io::ErrorKind::ConnectionRefused => {
            connect_error("HY000", 2002, "Connection refused")
        }
        other => connect_error("HY000", 2002, &other.to_string()),
    }
}

/// A value as the driver binds it.
fn bind(value: Value) -> mysql_async::Value {
    match value {
        Value::Null => mysql_async::Value::NULL,
        Value::Bool(b) => mysql_async::Value::Int(i64::from(b)),
        Value::Int(i) => mysql_async::Value::Int(i),
        Value::Float(f) => mysql_async::Value::Double(f),
        Value::Str(s) => mysql_async::Value::Bytes(s.as_bytes().to_vec()),
        other => mysql_async::Value::Bytes(crate::value::to_text(&other).into_bytes()),
    }
}

/// A fetched value: numbers as numbers (a `FLOAT` as the double its
/// shortest decimal reads as, as the server prints it; a float of fixed
/// fractional digits as the server prints it), dates and times as the
/// server prints them, anything else as bytes.
fn fetch(value: mysql_async::Value, column: &Column) -> Value {
    match value {
        mysql_async::Value::NULL => Value::Null,
        mysql_async::Value::Bytes(b) => Value::Str(Str::from(b)),
        mysql_async::Value::Int(i) => Value::Int(i),
        mysql_async::Value::UInt(u) => {
            i64::try_from(u).map_or_else(|_| Value::Str(Str::from(u.to_string())), Value::Int)
        }
        mysql_async::Value::Float(f) => at_decimals(f.to_string().parse().unwrap_or(f64::from(f)), column),
        mysql_async::Value::Double(d) => at_decimals(d, column),
        mysql_async::Value::Date(year, month, day, hour, minute, second, micros) => {
            let date = format!("{year:04}-{month:02}-{day:02}");
            if matches!(column.column_type(), ColumnType::MYSQL_TYPE_DATE | ColumnType::MYSQL_TYPE_NEWDATE) {
                return Value::Str(Str::from(date));
            }
            let time = format!("{date} {hour:02}:{minute:02}:{second:02}{}", fraction(micros, column.decimals()));
            Value::Str(Str::from(time))
        }
        mysql_async::Value::Time(negative, days, hours, minutes, seconds, micros) => {
            let hours = u64::from(days) * 24 + u64::from(hours);
            let sign = if negative { "-" } else { "" };
            let time = format!("{sign}{hours:02}:{minutes:02}:{seconds:02}{}", fraction(micros, column.decimals()));
            Value::Str(Str::from(time))
        }
    }
}

/// `NOT_FIXED_DEC`: a column whose floats print their shortest digits.
const NOT_FIXED_DEC: u8 = 31;

/// A float: as a number, or, when its column prints a fixed number of
/// fractional digits (`VAR_POP()` 4, a `DOUBLE(10,2)` 2), as the server
/// writes it at those digits.
fn at_decimals(value: f64, column: &Column) -> Value {
    let decimals = column.decimals();
    if decimals >= NOT_FIXED_DEC || !value.is_finite() {
        return Value::Float(value);
    }
    Value::Str(Str::from(format!("{value:.0$}", usize::from(decimals))))
}

/// The fractional seconds a column of `decimals` digits prints.
fn fraction(micros: u32, decimals: u8) -> String {
    if decimals == 0 || decimals > 6 {
        return String::new();
    }
    let digits = format!("{micros:06}");
    format!(".{}", &digits[..usize::from(decimals)])
}

#[cfg(test)]
mod tests {
    use super::fraction;

    #[test]
    fn fractions_print_the_columns_digits() {
        assert_eq!(fraction(678_000, 3), ".678");
        assert_eq!(fraction(5, 6), ".000005");
        assert_eq!(fraction(5, 0), "");
    }
}
