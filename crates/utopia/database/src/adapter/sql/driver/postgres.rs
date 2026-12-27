//! PostgreSQL over `tokio-postgres`.
//!
//! A statement comes with its values written in as literals (see
//! [`super::placeholders`]), as PHP's `pdo_pgsql` sends it with emulated
//! prepares, and runs over the extended protocol in one round trip (parse,
//! bind, describe, execute). A script of several statements, and
//! [`Conn::batch`], run over the simple protocol. A failed statement's
//! message is built as libpq builds it, its position shown as a `LINE n:`
//! excerpt of the statement.
//!
//! Results come in binary and keep their types: booleans, integers and
//! floats as such; text, `json`, `jsonb`, `numeric`, dates and times, UUIDs
//! and arrays as the text the server writes them in; PostGIS geometries as
//! their hex EWKB and pgvector vectors as `[1,2,3]`, as the server writes
//! them.

use std::borrow::Cow;
use std::fmt::Write as _;
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::sync::{Mutex, PoisonError};

use futures_util::TryStreamExt;
use tokio_postgres::config::SslMode;
use tokio_postgres::error::ErrorPosition;
use tokio_postgres::types::{FromSql, Kind, Type};
use tokio_postgres::{Client, Connection, NoTls, Socket};

use super::placeholders::several_statements;
use super::{Config, Dialect, Rows, connect_error, error, keywords};
use crate::error::{Error, Result};
use crate::value::{Str, Value};

/// The words of a statement that creates an extension.
const CREATE: &[u8] = b"CREATE";
const EXTENSION: &[u8] = b"EXTENSION";

/// The extension types a row can hold (read by name in [`text`]), as the
/// database names them.
const EXTENSION_TYPES: &str =
    "SELECT format_type(oid, NULL) FROM pg_type WHERE typname IN ('geometry', 'geography', 'vector') AND typtype = 'b'";

/// The setting that says whether a backslash is plain text in a quoted
/// literal, which the server reports whenever it changes.
const STANDARD_STRINGS: &str = "standard_conforming_strings";

/// One connection.
pub(crate) struct Conn {
    client: Client,
    /// Whether [`STANDARD_STRINGS`] is on, as the server last reported it.
    /// The connection holds it while it polls, so a query its poll answered
    /// reads it once the poll has stored the setting that query made.
    standard: Arc<Mutex<bool>>,
    /// Whether a transaction is open, as the statements run so far opened
    /// and closed one.
    transaction: bool,
    /// The kind of the last statement's failure ([`cause`]).
    cause: Cow<'static, str>,
}

impl Conn {
    /// Connects to the configured database, as the configured user (`postgres`
    /// by default), over TLS when `config.tls` is set (requires the
    /// `postgres-tls` feature).
    pub(crate) async fn connect(config: &Config) -> Result<Conn> {
        Self::connect_at(config, None).await
    }

    pub(super) async fn connect_at(config: &Config, address: Option<std::net::IpAddr>) -> Result<Conn> {
        let user = config.user.clone().unwrap_or_else(|| "postgres".to_owned());
        let mut pg = tokio_postgres::Config::new();
        pg.host(config.server())
            .port(config.port.unwrap_or(5432))
            .dbname(config.database.as_deref().filter(|d| !d.is_empty()).unwrap_or(&user))
            .user(&user)
            .connect_timeout(config.timeout);
        if let Some(address) = address {
            pg.hostaddr(address);
        }
        if let Some(password) = &config.password {
            pg.password(password);
        }
        // Box the connect future so tokio-postgres + rustls handshake state lives on the heap
        // rather than inflating every caller's async state machine in debug builds.
        let (client, standard) = if config.tls {
            pg.ssl_mode(SslMode::Require);
            Box::pin(connect_tls(&pg, config.timeout)).await?
        } else {
            pg.ssl_mode(SslMode::Disable);
            Box::pin(connect_with(&pg, NoTls, config.timeout)).await?
        };
        let conn = Conn { client, standard, transaction: false, cause: Cow::Borrowed("Other") };
        conn.learn_types().await.map_err(|e| error_of(&e, EXTENSION_TYPES))?;
        Ok(conn)
    }

    /// Has the client look up the [`EXTENSION_TYPES`] the database has.
    /// A statement looks up an unknown column type while its own rows wait
    /// unread: once they fill the client's buffer, the lookup's reply is
    /// never read, and a large result (a hundred vectors) hangs.
    async fn learn_types(&self) -> std::result::Result<(), tokio_postgres::Error> {
        let names: Vec<String> = self
            .client
            .simple_query(EXTENSION_TYPES)
            .await?
            .iter()
            .filter_map(|m| match m {
                tokio_postgres::SimpleQueryMessage::Row(row) => row.get(0).map(str::to_owned),
                _ => None,
            })
            .collect();
        if names.is_empty() {
            return Ok(());
        }
        let columns: Vec<String> = names.iter().map(|name| format!("NULL::{name}")).collect();
        self.client.prepare(&format!("SELECT {}", columns.join(", "))).await?;
        Ok(())
    }

    /// Learns the types of an extension a statement (or any statement of a
    /// script) created.
    async fn learn_extension(&self, sql: &str) -> Result<()> {
        if creates_extension(sql) {
            self.learn_types().await.map_err(|e| error_of(&e, EXTENSION_TYPES))?;
        }
        Ok(())
    }

    /// Whether [`STANDARD_STRINGS`] is on: a backslash in a quoted literal
    /// is then plain text, not an escape.
    pub(crate) fn standard_strings(&self) -> bool {
        *self.standard.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether a transaction is open (still after the connection closed:
    /// the transaction is then lost, not ended).
    pub(crate) fn in_transaction(&self) -> bool {
        self.transaction
    }

    /// Why the connection was lost, as one fixed word: how the last failed statement failed.
    pub(crate) fn cause(&self) -> &str {
        &self.cause
    }

    /// The error of a failed statement `sql`, its cause kept.
    fn failed(&mut self, e: &tokio_postgres::Error, sql: &str) -> Error {
        self.cause = cause(e);
        error_of(e, sql)
    }

    /// Follows a statement that ran: `BEGIN` opens a transaction, `COMMIT`
    /// and `ROLLBACK` (not to a savepoint) close it.
    fn track(&mut self, sql: &str) {
        match keywords(sql) {
            (first, _) if first == "BEGIN" || first == "START" => self.transaction = true,
            (first, _) if first == "COMMIT" || first == "END" || first == "ABORT" => self.transaction = false,
            (first, second) if first == "ROLLBACK" && second != "TO" && second != "PREPARED" => {
                self.transaction = false;
            }
            _ => {}
        }
    }

    /// One statement, its values written in (a script of several runs over
    /// the simple protocol, returning the last one's rows as text).
    pub(crate) async fn query(&mut self, sql: &str) -> Result<Rows> {
        let result =
            if several_statements(sql, Dialect::Postgres) { self.simple(sql).await } else { self.run(sql).await };
        match result {
            Ok(rows) => {
                self.track(sql);
                self.learn_extension(sql).await?;
                Ok(rows)
            }
            Err(e) => Err(self.failed(&e, sql)),
        }
    }

    /// Runs a statement over the extended protocol.
    async fn run(&self, sql: &str) -> std::result::Result<Rows, tokio_postgres::Error> {
        let stream = self.client.query_typed_raw(sql, std::iter::empty::<(&str, Type)>()).await?;
        let mut stream = pin!(stream);
        let mut rows = Vec::new();
        let mut columns = Vec::new();
        while let Some(row) = stream.try_next().await? {
            if columns.is_empty() {
                columns = row.columns().iter().map(|c| c.name().to_owned()).collect();
            }
            let mut out = Vec::with_capacity(row.len());
            for i in 0..row.len() {
                let raw: Raw<'_> = row.try_get(i)?;
                out.push(decode(&raw.ty, raw.bytes));
            }
            rows.push(out);
        }
        let affected = stream.rows_affected().unwrap_or(rows.len() as u64);
        Ok(Rows { columns, rows, affected, last_insert_id: 0, native: false })
    }

    /// Several queries without values over the simple protocol: the last
    /// one's rows, as text.
    async fn simple(&self, sql: &str) -> std::result::Result<Rows, tokio_postgres::Error> {
        let mut out = Rows::default();
        let mut fresh = true;
        for message in self.client.simple_query(sql).await? {
            match message {
                tokio_postgres::SimpleQueryMessage::RowDescription(columns) => {
                    out = Rows { columns: columns.iter().map(|c| c.name().to_owned()).collect(), ..Rows::default() };
                    fresh = false;
                }
                tokio_postgres::SimpleQueryMessage::Row(row) => {
                    let values =
                        (0..row.len()).map(|i| row.get(i).map_or(Value::Null, |v| Value::Str(Str::from(v)))).collect();
                    out.rows.push(values);
                }
                tokio_postgres::SimpleQueryMessage::CommandComplete(n) => {
                    if fresh {
                        out = Rows::default();
                    }
                    out.affected = n;
                    fresh = true;
                }
                _ => {}
            }
        }
        Ok(out)
    }

    /// Statements without values over the simple protocol: the rows the
    /// first one changed.
    pub(crate) async fn batch(&mut self, sql: &str) -> Result<u64> {
        let messages = self.client.simple_query(sql).await.map_err(|e| self.failed(&e, sql))?;
        self.track(sql);
        self.learn_extension(sql).await?;
        Ok(messages
            .iter()
            .find_map(|m| match m {
                tokio_postgres::SimpleQueryMessage::CommandComplete(n) => Some(*n),
                _ => None,
            })
            .unwrap_or(0))
    }

    /// `SELECT LASTVAL()`.
    pub(crate) async fn last_insert_id(&mut self) -> Result<Value> {
        let rows = self.query("SELECT LASTVAL()").await?;
        Ok(rows.rows.into_iter().next().and_then(|r| r.into_iter().next()).unwrap_or(Value::Null))
    }

    /// Closes the connection.
    pub(crate) async fn close(self) {
        drop(self.client);
    }
}

/// Whether a statement (or a statement of a script) is `CREATE EXTENSION`,
/// in any case and spacing.
fn creates_extension(sql: &str) -> bool {
    let b = sql.as_bytes();
    (0..b.len())
        .filter(|&i| b[i..].get(..EXTENSION.len()).is_some_and(|word| word.eq_ignore_ascii_case(EXTENSION)))
        .any(|i| {
            let before = b[..i].trim_ascii_end();
            before.len() < i
                && before.len() >= CREATE.len()
                && before[before.len() - CREATE.len()..].eq_ignore_ascii_case(CREATE)
        })
}

/// A fetched value as the server sent it, of any type.
struct Raw<'a> {
    ty: Type,
    bytes: Option<&'a [u8]>,
}

impl<'a> FromSql<'a> for Raw<'a> {
    fn from_sql(ty: &Type, raw: &'a [u8]) -> std::result::Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        Ok(Raw { ty: ty.clone(), bytes: Some(raw) })
    }

    fn from_sql_null(ty: &Type) -> std::result::Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        Ok(Raw { ty: ty.clone(), bytes: None })
    }

    fn accepts(_: &Type) -> bool {
        true
    }
}

fn be_i64(b: &[u8]) -> i64 {
    match b.len() {
        2 => i64::from(i16::from_be_bytes([b[0], b[1]])),
        4 => i64::from(i32::from_be_bytes([b[0], b[1], b[2], b[3]])),
        8 => i64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
        _ => 0,
    }
}

fn be_f32(b: &[u8]) -> f32 {
    b.try_into().map(f32::from_be_bytes).unwrap_or(0.0)
}

fn be_f64(b: &[u8]) -> f64 {
    b.try_into().map(f64::from_be_bytes).unwrap_or(0.0)
}

/// A `real` as the double its shortest decimal reads as.
fn widen(f: f32) -> f64 {
    f.to_string().parse().unwrap_or(f64::from(f))
}

/// A binary value of type `ty` as the crate's value.
fn decode(ty: &Type, bytes: Option<&[u8]>) -> Value {
    let Some(b) = bytes else { return Value::Null };
    match *ty {
        Type::BOOL => return Value::Bool(b.first().is_some_and(|c| *c != 0)),
        Type::INT2 | Type::INT4 | Type::INT8 => return Value::Int(be_i64(b)),
        Type::OID => return Value::Int(be_i64(b) & 0xffff_ffff),
        Type::FLOAT4 => return Value::Float(widen(be_f32(b))),
        Type::FLOAT8 => return Value::Float(be_f64(b)),
        _ => {}
    }
    Value::Str(Str::from(text(ty, b)))
}

/// A binary value of type `ty` as the text the server writes it in.
fn text(ty: &Type, b: &[u8]) -> String {
    match *ty {
        Type::BOOL => return (if b.first().is_some_and(|c| *c != 0) { "t" } else { "f" }).to_owned(),
        Type::INT2 | Type::INT4 | Type::INT8 => return be_i64(b).to_string(),
        Type::OID => return (be_i64(b) & 0xffff_ffff).to_string(),
        Type::FLOAT4 => return float_text(f64::from(be_f32(b)), true),
        Type::FLOAT8 => return float_text(be_f64(b), false),
        Type::NUMERIC => return numeric(b),
        Type::JSONB => return String::from_utf8_lossy(b.get(1..).unwrap_or_default()).into_owned(),
        Type::TIMESTAMP => return timestamp(be_i64(b), false),
        Type::TIMESTAMPTZ => return timestamp(be_i64(b), true),
        Type::DATE => return date(be_i64(b)),
        Type::TIME => return time_of_day(be_i64(b)),
        Type::UUID => return uuid(b),
        Type::INT2_VECTOR | Type::OID_VECTOR => {
            return array(b)
                .iter()
                .map(|e| e.as_deref().map(be_i64).unwrap_or(0).to_string())
                .collect::<Vec<_>>()
                .join(" ");
        }
        _ => {}
    }
    match ty.kind() {
        Kind::Domain(base) => return text(base, b),
        Kind::Array(element) => {
            let items: Vec<String> = array(b)
                .iter()
                .map(|e| match e {
                    None => "NULL".to_owned(),
                    Some(v) => quote_element(&text(element, v)),
                })
                .collect();
            return format!("{{{}}}", items.join(","));
        }
        _ => {}
    }
    match ty.name() {
        "geometry" | "geography" => b.iter().fold(String::with_capacity(b.len() * 2), |mut s, c| {
            let _ = write!(s, "{c:02X}");
            s
        }),
        "vector" if b.len() >= 4 => {
            let dims = usize::from(u16::from_be_bytes([b[0], b[1]]));
            let items: Vec<String> = (0..dims)
                .filter_map(|i| b.get(4 + i * 4..8 + i * 4))
                .map(|v| float_text(f64::from(be_f32(v)), true))
                .collect();
            format!("[{}]", items.join(","))
        }
        _ => String::from_utf8_lossy(b).into_owned(),
    }
}

/// A float as the server writes it: its shortest digits (of a `real` when
/// `single`), exponents from 1e15 (1e6 for `real`s) and below 1e-4.
fn float_text(f: f64, single: bool) -> String {
    if f.is_nan() {
        return "NaN".to_owned();
    }
    if f.is_infinite() {
        return if f > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    let shortest = if single { format!("{:e}", f as f32) } else { format!("{f:e}") };
    let (mantissa, exponent) = shortest.split_once('e').unwrap_or((&shortest, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let limit = if single { 6 } else { 15 };
    if exponent < -4 || exponent >= limit {
        let sign = if exponent < 0 { '-' } else { '+' };
        return format!("{mantissa}e{sign}{:02}", exponent.abs());
    }
    if single { (f as f32).to_string() } else { f.to_string() }
}

/// An element of an array as the server writes it: quoted when it holds
/// what would read otherwise.
fn quote_element(s: &str) -> String {
    let plain = !s.is_empty()
        && !s.eq_ignore_ascii_case("NULL")
        && !s.bytes().any(|c| matches!(c, b'{' | b'}' | b',' | b'"' | b'\\' | b' ' | b'\t' | b'\n' | b'\r'));
    if plain {
        return s.to_owned();
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// The elements of a binary array, in order (every dimension flattened).
fn array(b: &[u8]) -> Vec<Option<&[u8]>> {
    let int = |at: usize| b.get(at..at + 4).map_or(0, be_i64);
    let dims = int(0).max(0) as usize;
    let mut count = if dims == 0 { 0usize } else { 1 };
    for d in 0..dims {
        count = count.saturating_mul(int(12 + d * 8).max(0) as usize);
    }
    let mut at = 12 + dims * 8;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let len = int(at);
        at += 4;
        if len < 0 {
            out.push(None);
            continue;
        }
        let end = (at + len as usize).min(b.len());
        out.push(b.get(at..end));
        at = end;
    }
    out
}

/// A binary `numeric` as text.
fn numeric(b: &[u8]) -> String {
    let word = |at: usize| b.get(at..at + 2).map_or(0, |w| u16::from_be_bytes([w[0], w[1]]));
    let ndigits = usize::from(word(0));
    let weight = word(2) as i16 as i32;
    let sign = word(4);
    let dscale = usize::from(word(6));
    match sign {
        0xC000 => return "NaN".to_owned(),
        0xD000 => return "Infinity".to_owned(),
        0xF000 => return "-Infinity".to_owned(),
        _ => {}
    }
    let digit = |i: i32| if i >= 0 && (i as usize) < ndigits { word(8 + i as usize * 2) } else { 0 };
    let mut out = String::new();
    if sign == 0x4000 {
        out.push('-');
    }
    if weight < 0 {
        out.push('0');
    } else {
        for i in 0..=weight {
            let d = digit(i);
            if i == 0 {
                out.push_str(&d.to_string());
            } else {
                let _ = write!(out, "{d:04}");
            }
        }
    }
    if dscale > 0 {
        out.push('.');
        let mut fraction = String::new();
        let mut i = weight + 1;
        while fraction.len() < dscale {
            let _ = write!(fraction, "{:04}", digit(i));
            i += 1;
        }
        fraction.truncate(dscale);
        out.push_str(&fraction);
    }
    out
}

/// Microseconds since 2000-01-01 as `YYYY-MM-DD HH:MM:SS[.ffffff]` (and
/// `+00` for a `timestamptz`, as a UTC session writes it).
fn timestamp(micros: i64, zone: bool) -> String {
    if micros == i64::MAX {
        return "infinity".to_owned();
    }
    if micros == i64::MIN {
        return "-infinity".to_owned();
    }
    let days = micros.div_euclid(86_400_000_000);
    let rest = micros.rem_euclid(86_400_000_000);
    let mut out = format!("{} {}", date(days), time_of_day(rest));
    if zone {
        out.push_str("+00");
    }
    out
}

/// Days since 2000-01-01 as `YYYY-MM-DD`.
fn date(days: i64) -> String {
    if days == i64::from(i32::MAX) {
        return "infinity".to_owned();
    }
    if days == i64::from(i32::MIN) {
        return "-infinity".to_owned();
    }
    // Days since 0000-03-01 (Howard Hinnant's civil_from_days).
    let z = days + 10_957 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    if year <= 0 {
        return format!("{:04}-{month:02}-{day:02} BC", 1 - year);
    }
    format!("{year:04}-{month:02}-{day:02}")
}

/// Microseconds since midnight as `HH:MM:SS[.ffffff]`, trailing zeros of
/// the fraction dropped.
fn time_of_day(micros: i64) -> String {
    let seconds = micros / 1_000_000;
    let fraction = micros % 1_000_000;
    let mut out = format!("{:02}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60);
    if fraction != 0 {
        let digits = format!("{fraction:06}");
        out.push('.');
        out.push_str(digits.trim_end_matches('0'));
    }
    out
}

fn uuid(b: &[u8]) -> String {
    let mut out = String::with_capacity(36);
    for (i, c) in b.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            out.push('-');
        }
        let _ = write!(out, "{c:02x}");
    }
    out
}

/// Connects with `tls` and spawns the connection's background driver task,
/// tracking [`STANDARD_STRINGS`] as the server updates it.
async fn connect_with<T>(
    pg: &tokio_postgres::Config,
    tls: T,
    timeout: std::time::Duration,
) -> Result<(Client, Arc<Mutex<bool>>)>
where
    T: tokio_postgres::tls::MakeTlsConnect<Socket> + 'static,
    T::Stream: Send,
    Connection<Socket, T::Stream>: std::future::Future<Output = std::result::Result<(), tokio_postgres::Error>> + Send,
{
    let connected = utopia_async::timeout(timeout, pg.connect(tls)).await;
    let (client, mut connection) = match connected {
        Ok(Ok(pair)) => pair,
        Ok(Err(e)) => {
            let state = e.as_db_error().map_or("08006", |db| db.code().code());
            return Err(connect_error(state, FATAL_ERROR, &connection_message(&e)));
        }
        Err(_) => return Err(connect_error("08006", FATAL_ERROR, "timeout expired")),
    };
    let standard = Arc::new(Mutex::new(connection.parameter(STANDARD_STRINGS) != Some("off")));
    let watched = Arc::clone(&standard);
    utopia_async::spawn(async move {
        let ended = std::future::poll_fn(|cx| {
            let mut standard = watched.lock().unwrap_or_else(PoisonError::into_inner);
            let polled = Pin::new(&mut connection).poll(cx);
            *standard = connection.parameter(STANDARD_STRINGS) != Some("off");
            polled
        });
        if let Err(e) = ended.await {
            tracing::debug!("[Database] PostgreSQL connection ended: {e}");
        }
    });
    Ok((client, standard))
}

/// Connects over TLS, verifying the server against the WebPKI roots for its host name.
#[cfg(feature = "postgres-tls")]
async fn connect_tls(pg: &tokio_postgres::Config, timeout: std::time::Duration) -> Result<(Client, Arc<Mutex<bool>>)> {
    connect_with(pg, tls::MakeRustlsConnect::new(), timeout).await
}

/// Without `postgres-tls`, a connection that asks for TLS is refused rather than sent in the clear.
#[cfg(not(feature = "postgres-tls"))]
async fn connect_tls(
    _pg: &tokio_postgres::Config,
    _timeout: std::time::Duration,
) -> Result<(Client, Arc<Mutex<bool>>)> {
    Err(connect_error("08006", FATAL_ERROR, "TLS is not built in (utopia-database's postgres-tls feature)"))
}

#[cfg(feature = "postgres-tls")]
mod tls {
    use std::future::Future;
    use std::io::{self, IoSlice};
    use std::pin::Pin;
    use std::sync::{Arc, OnceLock};
    use std::task::{Context, Poll};

    use rustls::pki_types::ServerName;
    use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
    use tokio_postgres::tls::{ChannelBinding, MakeTlsConnect, TlsConnect, TlsStream};

    /// Shared `rustls::ClientConfig` built with an explicit `aws-lc-rs` provider and WebPKI roots,
    /// so connections never depend on a process-wide default provider or re-parse the root store.
    fn client_config() -> Arc<rustls::ClientConfig> {
        static CONFIG: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
        Arc::clone(CONFIG.get_or_init(|| {
            let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
            let mut roots = rustls::RootCertStore::empty();
            roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            let config = rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .expect("aws-lc-rs supports TLS 1.2 and 1.3")
                .with_root_certificates(roots)
                .with_no_client_auth();
            Arc::new(config)
        }))
    }

    pub(super) struct MakeRustlsConnect {
        config: Arc<rustls::ClientConfig>,
    }

    impl MakeRustlsConnect {
        pub(super) fn new() -> Self {
            Self { config: client_config() }
        }
    }

    impl<S> MakeTlsConnect<S> for MakeRustlsConnect
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        type Stream = RustlsStream<S>;
        type TlsConnect = RustlsConnect;
        type Error = rustls::pki_types::InvalidDnsNameError;

        fn make_tls_connect(&mut self, domain: &str) -> std::result::Result<Self::TlsConnect, Self::Error> {
            let server_name = ServerName::try_from(domain.to_owned())?;
            Ok(RustlsConnect { connector: tokio_rustls::TlsConnector::from(Arc::clone(&self.config)), server_name })
        }
    }

    pub(super) struct RustlsConnect {
        connector: tokio_rustls::TlsConnector,
        server_name: ServerName<'static>,
    }

    impl<S> TlsConnect<S> for RustlsConnect
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        type Stream = RustlsStream<S>;
        type Error = io::Error;
        type Future = Pin<Box<dyn Future<Output = io::Result<RustlsStream<S>>> + Send>>;

        fn connect(self, stream: S) -> Self::Future {
            Box::pin(async move {
                let stream = self.connector.connect(self.server_name, stream).await?;
                Ok(RustlsStream(stream))
            })
        }
    }

    pub(super) struct RustlsStream<S>(tokio_rustls::client::TlsStream<S>);

    impl<S: AsyncRead + AsyncWrite + Unpin> AsyncRead for RustlsStream<S> {
        fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.0).poll_read(cx, buf)
        }
    }

    impl<S: AsyncRead + AsyncWrite + Unpin> AsyncWrite for RustlsStream<S> {
        fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
            Pin::new(&mut self.0).poll_write(cx, buf)
        }

        fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.0).poll_flush(cx)
        }

        fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.0).poll_shutdown(cx)
        }

        fn is_write_vectored(&self) -> bool {
            self.0.is_write_vectored()
        }

        fn poll_write_vectored(
            mut self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            bufs: &[IoSlice<'_>],
        ) -> Poll<io::Result<usize>> {
            Pin::new(&mut self.0).poll_write_vectored(cx, bufs)
        }
    }

    impl<S: AsyncRead + AsyncWrite + Unpin> TlsStream for RustlsStream<S> {
        fn channel_binding(&self) -> ChannelBinding {
            // Advertise standard SCRAM-SHA-256 without channel binding (matching PHP's pdo_pgsql):
            // RFC 5929 tls-server-end-point requires hashing with the leaf cert's signature digest
            // (e.g. SHA-384 for ECDSA-P384 certs), which an X.509-parser-free implementation would
            // mis-hash and break auth on Let's Encrypt ECDSA certificates.
            ChannelBinding::none()
        }
    }
}

/// The message of a failed connection.
fn connection_message(e: &tokio_postgres::Error) -> String {
    match e.as_db_error() {
        Some(db) => format!("{}:  {}", db.severity(), db.message()),
        None => match std::error::Error::source(e) {
            Some(source) => format!("{e}: {source}"),
            None => e.to_string(),
        },
    }
}

/// libpq's `PGRES_FATAL_ERROR`, the result status pdo_pgsql reports as the
/// driver code (`errorInfo[1]`) of a failed statement.
const FATAL_ERROR: i64 = 7;

/// The kind of `e` as one fixed word, never its text, which may quote a statement's values.
fn cause(e: &tokio_postgres::Error) -> Cow<'static, str> {
    let io = std::error::Error::source(e).and_then(|source| source.downcast_ref::<std::io::Error>());
    match io {
        Some(io) => Cow::Owned(format!("{:?}", io.kind())),
        None if e.as_db_error().is_some() => Cow::Borrowed("Server"),
        None if e.is_closed() => Cow::Borrowed("ConnectionClosed"),
        None => Cow::Borrowed("Other"),
    }
}

/// The error of a failed statement `sql`: the server's SQLSTATE, the driver
/// code [`FATAL_ERROR`] and the message libpq builds (`ERROR:  ...`, the
/// `LINE n:` excerpt of a position, then the `DETAIL:`, `HINT:`, `QUERY:`
/// and `CONTEXT:` lines), without its last line break as `pdo_pgsql` trims
/// it; a closed connection is `08006`.
fn error_of(e: &tokio_postgres::Error, sql: &str) -> Error {
    if let Some(db) = e.as_db_error() {
        let mut message = format!("{}:  {}\n", db.severity(), db.message());
        match db.position() {
            Some(ErrorPosition::Original(position)) => message.push_str(&excerpt(sql, *position)),
            Some(ErrorPosition::Internal { position, query }) => message.push_str(&excerpt(query, *position)),
            None => {}
        }
        let lines = [
            ("DETAIL", db.detail()),
            ("HINT", db.hint()),
            (
                "QUERY",
                match db.position() {
                    Some(ErrorPosition::Internal { query, .. }) => Some(query.as_str()),
                    _ => None,
                },
            ),
            ("CONTEXT", db.where_()),
        ];
        for (label, line) in lines {
            if let Some(line) = line {
                let _ = writeln!(message, "{label}:  {line}");
            }
        }
        return error(db.code().code(), Some(FATAL_ERROR), message.trim_end_matches(['\r', '\n']));
    }
    if e.is_closed() || std::error::Error::source(e).is_some_and(|s| s.is::<std::io::Error>()) {
        return error("08006", None, "server closed the connection unexpectedly");
    }
    error("HY000", Some(FATAL_ERROR), &e.to_string())
}

/// The widest excerpt of a line libpq shows, and how near its end the
/// position may come before it is cut on the left.
const DISPLAY_SIZE: usize = 60;
const MIN_RIGHT_CUT: usize = 10;

/// libpq's `reportErrorPosition()`: the line of `query` holding character
/// `position` (from 1), cut to [`DISPLAY_SIZE`] columns around it with
/// `...`, and a `^` under it; empty when the position is outside it.
fn excerpt(query: &str, position: u32) -> String {
    let Some(at) = (position as usize).checked_sub(1) else { return String::new() };
    let chars: Vec<char> = query.chars().map(|c| if c == '\t' { ' ' } else { c }).collect();
    let mut columns = Vec::with_capacity(chars.len() + 1);
    let mut column = 0;
    let mut line = 1;
    let mut begin = 0;
    let mut end = chars.len();
    for (i, c) in chars.iter().enumerate() {
        columns.push(column);
        if *c == '\r' || *c == '\n' {
            if i >= at {
                end = i;
                break;
            }
            if *c == '\r' || i == 0 || chars[i - 1] != '\r' {
                line += 1;
            }
            begin = i + 1;
        }
        column += width(*c);
    }
    columns.push(column);
    if at > end {
        return String::new();
    }
    let (mut cut_begin, mut cut_end) = (false, false);
    if columns[end] - columns[begin] > DISPLAY_SIZE {
        if columns[begin] + DISPLAY_SIZE >= columns[at] + MIN_RIGHT_CUT {
            while columns[end] - columns[begin] > DISPLAY_SIZE {
                end -= 1;
            }
            cut_end = true;
        } else {
            while columns[at] + MIN_RIGHT_CUT < columns[end] {
                end -= 1;
                cut_end = true;
            }
            while columns[end] - columns[begin] > DISPLAY_SIZE {
                begin += 1;
                cut_begin = true;
            }
        }
    }
    let prefix = format!("LINE {line}: {}", if cut_begin { "..." } else { "" });
    let text: String = chars[begin..end].iter().collect();
    let indent = prefix.len() + columns[at] - columns[begin];
    format!("{prefix}{text}{}\n{}^\n", if cut_end { "..." } else { "" }, " ".repeat(indent))
}

/// The columns a character takes on screen: 2 for an East Asian wide one.
fn width(c: char) -> usize {
    let mut bytes = [0; 4];
    if php_std::mb::mb_strimwidth(c.encode_utf8(&mut bytes).as_bytes(), 1).is_empty() { 2 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_times_read_as_the_server_writes_them() {
        assert_eq!(timestamp(0, false), "2000-01-01 00:00:00");
        assert_eq!(timestamp(-1, false), "1999-12-31 23:59:59.999999");
        assert_eq!(timestamp(86_400_000_000 * 60 + 3_723_120_000, false), "2000-03-01 01:02:03.12");
        assert_eq!(date(-730_119), "0001-01-01");
        assert_eq!(date(-730_120), "0001-12-31 BC");
        assert_eq!(date(8766), "2024-01-01");
    }

    #[test]
    fn numerics_read_as_text() {
        // 1.250: ndigits 2, weight 0, sign +, dscale 3, digits [1, 2500].
        assert_eq!(numeric(&[0, 2, 0, 0, 0, 0, 0, 3, 0, 1, 9, 196]), "1.250");
        // -12345678: ndigits 2, weight 1, digits [1234, 5678].
        assert_eq!(numeric(&[0, 2, 0, 1, 0x40, 0, 0, 0, 4, 210, 22, 46]), "-12345678");
        // 0.05: ndigits 1, weight -1, dscale 2, digits [500].
        assert_eq!(numeric(&[0, 1, 255, 255, 0, 0, 0, 2, 1, 244]), "0.05");
    }

    #[test]
    fn floats_read_as_the_server_writes_them() {
        assert_eq!(float_text(0.1, false), "0.1");
        assert_eq!(float_text(1e20, false), "1e+20");
        assert_eq!(float_text(1.5e-7, false), "1.5e-07");
        assert_eq!(float_text(f64::from(0.1f32), true), "0.1");
        assert_eq!(float_text(f64::NEG_INFINITY, false), "-Infinity");
    }

    #[test]
    fn array_elements_are_quoted_when_needed() {
        assert_eq!(quote_element("a"), "a");
        assert_eq!(quote_element("a b"), "\"a b\"");
        assert_eq!(quote_element(""), "\"\"");
    }

    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        utopia_async::Runtime::new().expect("runtime").block_on(future)
    }

    #[cfg(not(feature = "postgres-tls"))]
    #[test]
    fn tls_is_refused_without_postgres_tls_feature() {
        let err = match block_on(Conn::connect(&Config::postgres("127.0.0.1", 1).tls(true))) {
            Ok(_) => panic!("expected TLS refusal"),
            Err(err) => err,
        };
        assert_eq!(err.state(), Some("08006"));
        assert!(err.message().contains("postgres-tls"), "unexpected error: {}", err.message());
    }

    #[test]
    fn plain_connection_sends_startup_without_ssl_request() {
        use std::io::Read as _;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let peer = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().expect("accept");
            let mut header = [0u8; 8];
            sock.read_exact(&mut header).expect("read startup header");
            header
        });

        let config = Config::postgres("127.0.0.1", port).timeout(std::time::Duration::from_secs(2));
        assert!(block_on(Conn::connect(&config)).is_err());

        let header = peer.join().expect("peer");
        // Protocol 3.0 (0x00030000), not SSLRequest (0x04d2162f).
        assert_eq!(&header[4..8], &[0x00, 0x03, 0x00, 0x00]);
    }

    #[cfg(feature = "postgres-tls")]
    #[test]
    fn tls_sends_ssl_request_and_refuses_cleartext_downgrade() {
        use std::io::{Read as _, Write as _};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let peer = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().expect("accept");
            let mut req = [0u8; 8];
            sock.read_exact(&mut req).expect("read SSLRequest");
            sock.write_all(b"N").expect("refuse SSL");
            req
        });

        let config = Config::postgres("127.0.0.1", port).tls(true).timeout(std::time::Duration::from_secs(2));
        let err = match block_on(Conn::connect(&config)) {
            Ok(_) => panic!("expected refusal when server rejects TLS"),
            Err(err) => err,
        };
        assert_eq!(err.state(), Some("08006"));
        // PostgreSQL SSLRequest: length 8 + code 80877103 (0x04d2162f).
        assert_eq!(peer.join().expect("peer"), [0, 0, 0, 8, 0x04, 0xd2, 0x16, 0x2f]);
    }

    #[cfg(feature = "postgres-tls")]
    #[test]
    fn tls_starts_rustls_client_hello_after_ssl_accept() {
        use std::io::{Read as _, Write as _};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let peer = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().expect("accept");
            let mut req = [0u8; 8];
            sock.read_exact(&mut req).expect("read SSLRequest");
            sock.write_all(b"S").expect("accept SSL");
            let mut hello = [0u8; 256];
            let n = sock.read(&mut hello).expect("read ClientHello");
            (req, hello[..n].to_vec())
        });

        let config = Config::postgres("127.0.0.1", port).tls(true).timeout(std::time::Duration::from_secs(2));
        assert!(block_on(Conn::connect(&config)).is_err());

        let (req, hello) = peer.join().expect("peer");
        assert_eq!(req, [0, 0, 0, 8, 0x04, 0xd2, 0x16, 0x2f]);
        // TLS Handshake record (0x16) with legacy TLS 1.0/1.2 record version (0x03 0x01..=0x03).
        assert!(hello.len() > 5, "expected TLS ClientHello bytes, got {}", hello.len());
        assert_eq!(hello[0], 0x16);
        assert_eq!(hello[1], 0x03);
    }
}
