//! MariaDB and MySQL over `mysql_async`.
//!
//! A statement comes with its values written in as literals (see
//! [`super::placeholders`]), as PHP's `pdo_mysql` sends it with emulated
//! prepares, and runs over the text protocol, so a script of several
//! queries runs whole: its first result is returned and any query's failure
//! fails it. The server sends every value as its text, and so it comes.

use std::borrow::Cow;

use mysql_async::prelude::Queryable;
use mysql_async::{Conn as Connection, OptsBuilder, QueryResult, TextProtocol};

use super::{Config, Rows, connect_error, error};
use crate::error::{Error, Result};
use crate::value::{Str, Value};

/// `SERVER_STATUS_IN_TRANS`.
const SERVER_STATUS_IN_TRANS: u16 = 0x0001;

/// `SERVER_STATUS_NO_BACKSLASH_ESCAPES`.
const SERVER_STATUS_NO_BACKSLASH_ESCAPES: u16 = 0x0200;

/// The size of a row from which a connection is renewed
/// (`Connection::plan_renewal`).
const LARGE_ROW: usize = 128 * 1024;

/// One connection.
pub(crate) struct Conn {
    conn: Option<Connection>,
    /// The server status of the last result.
    status: u16,
    /// The id the last statement's insert generated.
    last_insert_id: u64,
    /// The size of the largest row read, in bytes of its values.
    largest_row: usize,
    /// Why the connection is lost, once it is ([`Conn::cause`]).
    cause: Cow<'static, str>,
}

/// The cause of a statement whose caller stopped waiting, which closes its connection
/// ([`InFlight`]).
const ABANDONED: &str = "Abandoned";

/// The cause of a connection that closed without a failed statement.
const CLOSED: &str = "ConnectionClosed";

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
            .max_allowed_packet(Some(1 << 30))
            .wait_timeout(Some(28800));
        let opts = if config.tls { tls(opts)? } else { opts };
        let conn = match utopia_async::timeout(config.timeout, Connection::new(opts)).await {
            Ok(Ok(conn)) => conn,
            Ok(Err(e)) => return Err(connection_error(&e)),
            Err(_) => return Err(connect_error("HY000", 2002, "Connection timed out")),
        };
        // The status the handshake reported: `NO_BACKSLASH_ESCAPES` before any statement runs.
        let status = conn.last_ok_packet().map_or(0, |ok| ok.status_flags().bits());
        Ok(Conn { conn: Some(conn), status, last_insert_id: 0, largest_row: 0, cause: Cow::Borrowed(CLOSED) })
    }

    /// Whether the server reported an open transaction with its last result.
    pub(crate) fn in_transaction(&self) -> bool {
        self.status & SERVER_STATUS_IN_TRANS != 0
    }

    /// Whether a backslash is plain text in a quoted literal: the server
    /// reported `NO_BACKSLASH_ESCAPES` with its last result.
    pub(crate) fn no_backslash_escapes(&self) -> bool {
        self.status & SERVER_STATUS_NO_BACKSLASH_ESCAPES != 0
    }

    /// Why the connection was lost, as one fixed word: how the last statement that reached the
    /// server failed ([`cause`]), or [`ABANDONED`].
    pub(crate) fn cause(&self) -> &str {
        &self.cause
    }

    /// The id the last statement's insert generated (0 for none).
    pub(crate) fn last_insert_id(&self) -> u64 {
        self.last_insert_id
    }

    /// Whether a row of [`LARGE_ROW`] bytes or more was read.
    pub(crate) fn read_large_row(&self) -> bool {
        self.largest_row >= LARGE_ROW
    }

    /// One statement, its values written in, as text.
    ///
    /// A caller that stops waiting (its future dropped) closes the connection
    /// ([`InFlight`]), and the next statement finds it gone.
    pub(crate) async fn query(&mut self, sql: &[u8]) -> Result<Rows> {
        let Some(conn) = self.conn.take() else { return Err(gone()) };
        let mut flight = InFlight(Some(conn));
        let Some(conn) = flight.0.as_mut() else { return Err(gone()) };
        self.cause = Cow::Borrowed(ABANDONED);
        let outcome = match conn.query_iter(sql).await {
            Ok(result) => read(result, &mut self.largest_row).await,
            Err(e) => Err(e),
        };
        self.cause = outcome.as_ref().err().map_or(Cow::Borrowed(CLOSED), cause);
        let outcome = outcome.map_err(error_of);
        self.conn = flight.0.take();
        self.settle();
        let rows = outcome?;
        self.last_insert_id = rows.last_insert_id;
        Ok(rows)
    }

    /// Statements without values, as text: the first one's changed rows.
    pub(crate) async fn batch(&mut self, sql: &str) -> Result<u64> {
        self.query(sql.as_bytes()).await.map(|rows| rows.affected)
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

/// A connection whose statement is running. Dropped before the statement's
/// result is read (its caller stopped waiting), it closes the socket at once,
/// without reading the rest of the result: `mysql_async` would otherwise keep
/// the connection with the result pending, so the next statement on it would
/// wait for the abandoned one to finish and then read its rows or its error
/// as its own. A proxy in front of the server (ProxySQL) kills the server's
/// statement when its client leaves; a server reached directly stops it at
/// the statement's timeout.
struct InFlight(Option<Connection>);

impl Drop for InFlight {
    fn drop(&mut self) {
        if let Some(conn) = self.0.take() {
            // `disconnect()` marks the connection disconnected on its first poll; dropped then,
            // the connection closes its stream instead of draining the result in the background.
            let _ = futures_util::FutureExt::now_or_never(conn.disconnect());
        }
    }
}

/// `opts` over TLS, the server verified against the WebPKI roots for its host name.
#[cfg(feature = "mariadb-tls")]
fn tls(opts: OptsBuilder) -> Result<OptsBuilder> {
    Ok(opts.ssl_opts(Some(mysql_async::SslOpts::default())))
}

/// Without `mariadb-tls`, a connection that asks for TLS is refused rather than sent in the clear.
#[cfg(not(feature = "mariadb-tls"))]
fn tls(_opts: OptsBuilder) -> Result<OptsBuilder> {
    Err(connect_error("HY000", 2026, "TLS is not built in (utopia-database's mariadb-tls feature)"))
}

/// Reads every result of a statement: the first one's rows; the failure of
/// any query fails it. Raises `largest_row` to the size of the largest row
/// of any result.
async fn read(mut result: QueryResult<'_, '_, TextProtocol>, largest_row: &mut usize) -> mysql_async::Result<Rows> {
    let mut first: Option<Rows> = None;
    loop {
        let affected = result.affected_rows();
        let insert_id = result.last_insert_id().unwrap_or(0);
        let columns = result.columns().unwrap_or_else(|| Vec::new().into());
        let mut rows = Vec::new();
        loop {
            match result.next().await {
                Ok(Some(row)) => {
                    let values = row.unwrap_raw();
                    *largest_row = (*largest_row).max(values.iter().map(size).sum());
                    if first.is_none() {
                        rows.push(values.into_iter().map(fetch).collect());
                    }
                }
                Ok(None) => break,
                Err(e) => return Err(e),
            }
        }
        if first.is_none() {
            let has_rows = !columns.is_empty();
            first = Some(Rows {
                columns: columns.iter().map(|c| c.name_str().into_owned()).collect(),
                affected: if has_rows { rows.len() as u64 } else { affected },
                last_insert_id: if has_rows { 0 } else { insert_id },
                rows,
                native: false,
            });
        }
        if result.columns().is_none() {
            // No further result: a query failing after the last one leaves
            // its error on the connection.
            result.next().await?;
            break;
        }
    }
    Ok(first.unwrap_or_default())
}

/// `CR_SERVER_GONE_ERROR`.
fn gone() -> Error {
    error("HY000", Some(2006), "MySQL server has gone away")
}

/// The kind of `e` as one fixed word, never its text, which may quote a statement's values.
fn cause(e: &mysql_async::Error) -> Cow<'static, str> {
    use mysql_async::{DriverError, Error, IoError};
    Cow::Borrowed(match e {
        Error::Io(IoError::Io(io)) => return Cow::Owned(format!("{:?}", io.kind())),
        Error::Io(_) => "Tls",
        Error::Driver(DriverError::ConnectionClosed) => CLOSED,
        Error::Driver(DriverError::PacketOutOfOrder) => "PacketOutOfOrder",
        Error::Driver(DriverError::PacketTooLarge) => "PacketTooLarge",
        Error::Driver(DriverError::UnexpectedPacket { .. }) => "UnexpectedPacket",
        Error::Driver(_) => "Driver",
        Error::Server(_) => "Server",
        _ => "Other",
    })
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

/// The bytes a fetched value took.
fn size(value: &Option<mysql_async::Value>) -> usize {
    match value {
        Some(mysql_async::Value::Bytes(b)) => b.len(),
        _ => 0,
    }
}

/// A fetched value: its text, or `NULL`.
fn fetch(value: Option<mysql_async::Value>) -> Value {
    match value {
        Some(mysql_async::Value::Bytes(b)) => Value::Str(Str::from(b)),
        Some(mysql_async::Value::NULL) | None => Value::Null,
        Some(other) => Value::Str(Str::from(other.as_sql(true))),
    }
}
