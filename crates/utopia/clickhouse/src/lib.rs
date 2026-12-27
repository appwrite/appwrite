//! Async ClickHouse HTTP client for bulk inserts, built on [`utopia_client`], [`utopia_dsn`], and
//! [`utopia_query`].
//!
//! Connects from a `clickhouse://`, `http://`, or `https://` DSN (with optional `?secure=true`),
//! compiles `INSERT ... FORMAT ...` envelopes and bodies through [`utopia_query::builder::ClickHouse`],
//! and ships them through [`utopia_client::Client`] with configurable timeouts, keep-alive idle
//! limits, ClickHouse HTTP settings, and deduplicated retries.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Duration;

use bytes::Bytes;
use utopia_client::{Client as HttpClient, Error as HttpError, HyperAdapter};
use utopia_dsn::Dsn;
use utopia_query::Value;
use utopia_query::builder::{ClickHouse as Builder, Format, FormattedInsertStatement};

/// Default HTTP request timeout for an insert batch.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Default idle connection keep-alive timeout. Kept below ClickHouse's server keep-alive
/// timeout so inserts are not sent on a connection the server has just closed.
pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(5);

/// Result alias for [`Error`].
pub type Result<T> = std::result::Result<T, Error>;

/// Failures returned by [`Client`].
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The ClickHouse DSN or database name is invalid.
    #[error("Invalid ClickHouse DSN: {0}")]
    Dsn(String),
    /// `utopia-query` refused the table identifier, format, or rows.
    #[error("{0}")]
    Query(#[from] utopia_query::Error),
    /// The HTTP request failed before a response arrived (DNS, connect, TLS, reset, or client setup).
    #[error("{0}")]
    Http(String),
    /// The request exceeded the configured timeout.
    #[error("ClickHouse request timed out after {0:?}")]
    Timeout(Duration),
    /// ClickHouse answered with a non-2xx HTTP status.
    #[error("HTTP {status}: {body}")]
    Server {
        /// HTTP status code returned by ClickHouse.
        status: u16,
        /// Response body returned by ClickHouse.
        body: String,
    },
}

impl Error {
    /// The HTTP status code when ClickHouse rejected the request.
    pub const fn status(&self) -> Option<u16> {
        match self {
            Error::Server { status, .. } => Some(*status),
            _ => None,
        }
    }

    /// Whether ClickHouse answered with a 4xx status (refused input or auth failure).
    pub const fn is_client_error(&self) -> bool {
        matches!(self, Error::Server { status, .. } if *status >= 400 && *status < 500)
    }

    /// Whether ClickHouse answered with HTTP 400 Bad Request (refused rows or query).
    pub const fn is_bad_request(&self) -> bool {
        matches!(self, Error::Server { status: 400, .. })
    }

    /// Short error category name suitable for span `error.type` attributes.
    pub const fn kind(&self) -> &'static str {
        match self {
            Error::Dsn(_) => "utopia_clickhouse::Dsn",
            Error::Query(_) => "utopia_query::Error",
            Error::Http(_) | Error::Timeout(_) => "utopia_clickhouse::Http",
            Error::Server { .. } => "ClickHouse",
        }
    }
}

/// An async ClickHouse HTTP client.
#[derive(Clone)]
pub struct Client {
    http: HttpClient,
    base_url: String,
    user: String,
    database: Option<String>,
    timeout: Duration,
    retries: Vec<Duration>,
    settings: Vec<(String, String)>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("base_url", &self.base_url)
            .field("user", &self.user)
            .field("database", &self.database())
            .field("timeout", &self.timeout)
            .field("retries", &self.retries)
            .field("settings", &self.settings)
            .finish()
    }
}

impl Client {
    /// Builds a client from a `clickhouse://`, `http://`, or `https://` DSN.
    ///
    /// When the DSN path is empty, [`Self::database`] resolves to `"default"` unless overridden
    /// with [`Self::with_database`] or [`Self::with_default_database`].
    pub fn from_dsn(dsn: &str) -> Result<Self> {
        let parsed = Dsn::parse(dsn).map_err(|error| Error::Dsn(error.to_string()))?;
        let text = |value: Option<&[u8]>| String::from_utf8_lossy(value.unwrap_or_default()).into_owned();
        let secure = parsed.scheme().eq_ignore_ascii_case("https")
            || parsed
                .param("secure")
                .ok()
                .flatten()
                .is_some_and(|value| value.trim_ascii().eq_ignore_ascii_case(b"true"));
        let host = parsed.host();
        if host.is_empty() {
            return Err(Error::Dsn("Missing ClickHouse host".into()));
        }
        let authority_host =
            if host.contains(':') && !host.starts_with('[') { format!("[{host}]") } else { host.to_string() };
        let port = parsed.port().unwrap_or(8123);
        let path = text(Some(parsed.path())).trim_start_matches('/').to_string();
        let database = if path.is_empty() {
            None
        } else {
            if !is_identifier(&path) {
                return Err(Error::Dsn(format!("Invalid ClickHouse identifier: {path}")));
            }
            Some(path)
        };
        let user = match text(parsed.user()) {
            user if user.is_empty() => "default".to_string(),
            user => user,
        };
        let password = text(parsed.password());

        let base_url = format!("{}://{authority_host}:{port}/", if secure { "https" } else { "http" });
        // ClickHouse prepends URL SQL to the body, so even a SELECT body
        // can complete an INSERT. Allow only bound parameters and a read-only mode in the URL.
        let adapter = HyperAdapter::retry_reused(|request| {
            let read_only = request.uri().query().is_none_or(|query| {
                query
                    .split('&')
                    .all(|field| field.starts_with("param_") || matches!(field, "readonly=1" | "readonly=2"))
            });
            read_only
                && request
                    .body()
                    .trim_ascii_start()
                    .split(|b| b.is_ascii_whitespace())
                    .next()
                    .is_some_and(|word| word.eq_ignore_ascii_case(b"SELECT"))
        });
        let http = HttpClient::with_adapter(adapter)
            .with_base_uri(&base_url)
            .map_err(|error| Error::Dsn(error.to_string()))?
            .with_timeout(DEFAULT_TIMEOUT)
            .with_pool_idle_timeout(DEFAULT_IDLE_TIMEOUT)
            .with_header("X-ClickHouse-User", &user)
            .map_err(|error| Error::Dsn(error.to_string()))?
            .with_header("X-ClickHouse-Key", &password)
            .map_err(|error| Error::Dsn(error.to_string()))?;

        Ok(Self { http, base_url, user, database, timeout: DEFAULT_TIMEOUT, retries: Vec::new(), settings: Vec::new() })
    }

    /// The resolved ClickHouse database name (defaulting to `"default"`).
    pub fn database(&self) -> &str {
        self.database.as_deref().unwrap_or("default")
    }

    /// Explicitly sets the ClickHouse database, overriding any database from the DSN.
    pub fn with_database(mut self, database: impl Into<String>) -> Result<Self> {
        let database = database.into();
        if !is_identifier(&database) {
            return Err(Error::Dsn(format!("Invalid ClickHouse identifier: {database}")));
        }
        self.database = Some(database);
        Ok(self)
    }

    /// Sets the fallback ClickHouse database used when the DSN did not name one.
    pub fn with_default_database(mut self, database: impl Into<String>) -> Result<Self> {
        let database = database.into();
        if !is_identifier(&database) {
            return Err(Error::Dsn(format!("Invalid ClickHouse identifier: {database}")));
        }
        if self.database.is_none() {
            self.database = Some(database);
        }
        Ok(self)
    }

    /// Sets the per-attempt HTTP request timeout (default: [`DEFAULT_TIMEOUT`]).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self.http = self.http.with_timeout(timeout);
        self
    }

    /// Sets the idle keep-alive timeout for pooled connections (default: [`DEFAULT_IDLE_TIMEOUT`]).
    pub fn with_idle_timeout(mut self, idle: Duration) -> Result<Self> {
        self.http = self.http.with_pool_idle_timeout(idle);
        Ok(self)
    }

    /// Sets retry backoffs applied on transient failures (network errors, timeouts, or non-4xx
    /// HTTP responses). Each retry resends the exact same body; 4xx responses are never retried.
    pub fn with_retries(mut self, waits: impl Into<Vec<Duration>>) -> Self {
        self.retries = waits.into();
        self
    }

    /// Appends a ClickHouse HTTP query setting (for example `("async_insert", "0")`).
    pub fn with_setting(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.settings.push((key.into(), value.into()));
        self
    }

    /// Enables ClickHouse block deduplication on the table and its dependent materialized views
    /// (`insert_deduplicate=1` and `deduplicate_blocks_in_dependent_materialized_views=1`).
    pub fn with_deduplicate(self) -> Self {
        self.with_setting("insert_deduplicate", "1")
            .with_setting("deduplicate_blocks_in_dependent_materialized_views", "1")
    }

    /// Sends a pre-compiled [`FormattedInsertStatement`] produced by [`utopia_query`].
    pub async fn execute_insert(&self, statement: &FormattedInsertStatement) -> Result<()> {
        let content_type = match statement.format.as_str() {
            "JSONEachRow" => "application/x-ndjson",
            "TabSeparated" => "text/tab-separated-values; charset=utf-8",
            _ => "text/plain; charset=utf-8",
        };
        let body = Bytes::from(statement.body.clone().unwrap_or_default());
        self.send_with_retries(&statement.query, content_type, body).await
    }

    /// Compiles and sends a fixed-schema `JSONEachRow` insert via
    /// [`utopia_query::builder::ClickHouse::bulk_insert`].
    ///
    /// When `columns` is empty, columns are derived from the first row's keys.
    pub async fn insert(&self, table: &str, rows: impl IntoIterator<Item = Value>, columns: Vec<String>) -> Result<()> {
        let statement = Builder::new().from(table, "").bulk_insert(Format::JSONEachRow, rows, columns)?;
        self.execute_insert(&statement).await
    }

    /// Compiles and sends a columnless/sparse `JSONEachRow` insert via
    /// [`utopia_query::builder::ClickHouse::bulk_insert_sparse`].
    ///
    /// Each row keeps only its own keys so omitted columns take their ClickHouse defaults.
    pub async fn insert_sparse(&self, table: &str, rows: impl IntoIterator<Item = Value>) -> Result<()> {
        let statement = Builder::new().from(table, "").bulk_insert_sparse(Format::JSONEachRow, rows)?;
        self.execute_insert(&statement).await
    }

    /// Sends a pre-serialized `JSONEachRow` NDJSON body into `table`, using
    /// [`utopia_query::builder::ClickHouse::insert_format`] to quote and validate the
    /// columnless `INSERT INTO <table> FORMAT JSONEachRow` envelope.
    pub async fn insert_json_each_row(&self, table: &str, body: impl Into<Bytes>) -> Result<()> {
        let statement = Builder::new()
            .from(table, "")
            .insert_format(Format::JSONEachRow.as_str(), Vec::<String>::new())?
            .formatted_insert()?
            .expect("insert_format was just set");
        self.send_with_retries(&statement.query, "application/x-ndjson", body.into()).await
    }

    /// Runs a read query and returns ClickHouse's response body. `sql` is sent as the request
    /// body; each `(name, value)` of `params` fills the query parameter `{name:Type}`
    /// (`param_<name>=<value>`). A SELECT with only bindings and `readonly=1` or
    /// `readonly=2` in the URL retries once on a reused connection reset or closed before headers.
    pub async fn select(&self, sql: &str, params: &[(String, String)]) -> Result<Bytes> {
        let mut query: Vec<(String, &str)> = Vec::with_capacity(params.len() + self.settings.len());
        for (name, value) in params {
            query.push((format!("param_{name}"), value.as_str()));
        }
        for (key, value) in &self.settings {
            query.push((key.clone(), value.as_str()));
        }
        let outcome = self
            .http
            .post("")
            .query(&query)
            .header("content-type", "text/plain; charset=utf-8")
            .header("X-ClickHouse-Database", self.database())
            .body(Bytes::from(sql.to_owned()))
            .send()
            .await;
        let response = match outcome {
            Ok(response) => response,
            Err(HttpError::Timeout(_)) => return Err(Error::Timeout(self.timeout)),
            Err(error) => return Err(Error::Http(error.to_string())),
        };
        let status = response.status().as_u16();
        let body = response.into_body();
        if !(200..300).contains(&status) {
            return Err(Error::Server { status, body: String::from_utf8_lossy(&body).into_owned() });
        }
        Ok(body)
    }

    async fn send_with_retries(&self, sql: &str, content_type: &str, body: Bytes) -> Result<()> {
        for wait in &self.retries {
            match self.send_once(sql, content_type, body.clone()).await {
                Err(error) if !error.is_client_error() => utopia_async::sleep(*wait).await,
                result => return result,
            }
        }
        self.send_once(sql, content_type, body).await
    }

    async fn send_once(&self, sql: &str, content_type: &str, body: Bytes) -> Result<()> {
        let mut params: Vec<(&str, &str)> = Vec::with_capacity(1 + self.settings.len());
        params.push(("query", sql));
        for (key, value) in &self.settings {
            params.push((key.as_str(), value.as_str()));
        }

        let status = AtomicU16::new(0);
        let mut error_body = Vec::new();
        let outcome = self
            .http
            .post("")
            .query(&params)
            .header("content-type", content_type)
            .header("X-ClickHouse-Database", self.database())
            .body(body)
            .stream_with(
                |parts| {
                    status.store(parts.status.as_u16(), Ordering::Relaxed);
                    Ok(())
                },
                |chunk| {
                    let code = status.load(Ordering::Relaxed);
                    if !(200..300).contains(&code) {
                        error_body.extend_from_slice(&chunk);
                    }
                    Ok(())
                },
            )
            .await;

        let code = status.load(Ordering::Relaxed);
        if code != 0 {
            if (200..300).contains(&code) {
                // Once ClickHouse acknowledges the insert with 2xx headers, treat a stalled or
                // truncated response body as best-effort so callers never retry a committed batch.
                return Ok(());
            }
            let body = String::from_utf8_lossy(&error_body).into_owned();
            return Err(Error::Server { status: code, body });
        }

        match outcome {
            Ok(_) => Ok(()),
            Err(HttpError::Timeout(_)) => Err(Error::Timeout(self.timeout)),
            Err(error) => Err(Error::Http(error.to_string())),
        }
    }
}

/// Formats a Unix timestamp in milliseconds as a UTC ClickHouse `DateTime64(3)` string
/// (`YYYY-MM-DD HH:MM:SS.mmm`).
///
/// ```
/// assert_eq!(utopia_clickhouse::datetime64(0), "1970-01-01 00:00:00.000");
/// assert_eq!(utopia_clickhouse::datetime64(1_764_442_800_007), "2025-11-29 19:00:00.007");
/// assert_eq!(utopia_clickhouse::datetime64(-1), "1969-12-31 23:59:59.999");
/// ```
pub fn datetime64(millis: i64) -> String {
    let seconds = millis.div_euclid(1_000);
    let ms = millis.rem_euclid(1_000);
    let days = seconds.div_euclid(86_400);
    let sod = seconds.rem_euclid(86_400);
    let hour = sod / 3_600;
    let minute = (sod % 3_600) / 60;
    let second = sod % 60;

    // Howard Hinnant's civil-from-days algorithm: proleptic Gregorian calendar from days since 1970-01-01.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe as i64 + era * 400 + i64::from(month <= 2);

    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{ms:03}")
}

/// `/^[A-Za-z_][A-Za-z0-9_]*$/`: safe unquoted ClickHouse database identifier.
fn is_identifier(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(|first: char| first.is_ascii_digit())
        && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use utopia_query::Array;

    use super::*;

    async fn read_request(socket: &mut tokio::net::TcpStream) -> String {
        let mut raw = Vec::new();
        let mut buffer = [0u8; 4096];
        loop {
            let read = socket.read(&mut buffer).await.unwrap();
            if read == 0 {
                break;
            }
            raw.extend_from_slice(&buffer[..read]);
            let text = String::from_utf8_lossy(&raw);
            let Some(end) = text.find("\r\n\r\n") else {
                continue;
            };
            let length: usize = text[..end]
                .lines()
                .find_map(|line| {
                    let lower = line.to_ascii_lowercase();
                    lower.strip_prefix("content-length:").map(|value| value.trim().parse().unwrap())
                })
                .unwrap_or(0);
            if raw.len() >= end + 4 + length {
                break;
            }
        }
        String::from_utf8_lossy(&raw).into_owned()
    }

    async fn server(statuses: &'static [u16]) -> (u16, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = requests.clone();
        tokio::spawn(async move {
            for status in statuses {
                let (mut socket, _) = listener.accept().await.unwrap();
                let request = read_request(&mut socket).await;
                seen.lock().unwrap().push(request);
                let body = if *status >= 400 { "bad request" } else { "" };
                let response =
                    format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                socket.write_all(response.as_bytes()).await.unwrap();
            }
        });
        (port, requests)
    }

    #[test]
    fn datetime64_formats_utc_milliseconds() {
        assert_eq!(datetime64(0), "1970-01-01 00:00:00.000");
        assert_eq!(datetime64(-1), "1969-12-31 23:59:59.999");
        assert_eq!(datetime64(-86_400_000), "1969-12-31 00:00:00.000");
        assert_eq!(datetime64(1_764_442_800_007), "2025-11-29 19:00:00.007");
        // Leap day in a 4-year leap year (2024-02-29 23:59:59.500 UTC).
        assert_eq!(datetime64(1_709_251_199_500), "2024-02-29 23:59:59.500");
        // Leap day in a 400-year leap century (2000-02-29 00:00:00.000 UTC).
        assert_eq!(datetime64(951_782_400_000), "2000-02-29 00:00:00.000");
        // Non-leap century: 1900-02-28 rolls straight to 1900-03-01.
        assert_eq!(datetime64(-2_203_891_200_001), "1900-02-28 23:59:59.999");
        assert_eq!(datetime64(-2_203_891_200_000), "1900-03-01 00:00:00.000");
    }

    #[test]
    fn from_dsn_parses_defaults_and_rejects_invalid_database() {
        let client = Client::from_dsn("clickhouse://localhost").unwrap();
        assert_eq!(client.base_url, "http://localhost:8123/");
        assert_eq!(client.user, "default");
        assert_eq!(client.database(), "default");

        let secure = Client::from_dsn("clickhouse://u:p@ch.internal:8443/?secure=true")
            .unwrap()
            .with_default_database("analytics")
            .unwrap();
        assert_eq!(secure.base_url, "https://ch.internal:8443/");
        assert_eq!(secure.user, "u");
        assert_eq!(secure.database(), "analytics");

        let preserved = Client::from_dsn("https://u:p@ch.internal:8443/appwrite")
            .unwrap()
            .with_default_database("analytics")
            .unwrap();
        assert_eq!(preserved.base_url, "https://ch.internal:8443/");
        assert_eq!(preserved.database(), "appwrite");

        let overridden = preserved.with_database("custom").unwrap();
        assert_eq!(overridden.database(), "custom");

        let invalid = Client::from_dsn("clickhouse://localhost:8123/123bad").unwrap_err();
        assert!(matches!(invalid, Error::Dsn(_)));
        assert!(matches!(client.with_database("123bad"), Err(Error::Dsn(_))));
    }

    #[tokio::test]
    async fn only_a_read_reset_on_a_reused_socket_is_replayed() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = Client::from_dsn(&format!("clickhouse://{}", listener.local_addr().unwrap())).unwrap();
        let server = tokio::spawn(async move {
            let (mut first, _) = listener.accept().await.unwrap();
            read_request(&mut first).await;
            first.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").await.unwrap();
            let read = read_request(&mut first).await;
            assert!(read.ends_with("SELECT {p0:String}"));
            first.set_zero_linger().unwrap();
            drop(first);

            let (mut fresh, _) = listener.accept().await.unwrap();
            assert_eq!(read_request(&mut fresh).await, read);
            fresh.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").await.unwrap();
            assert!(read_request(&mut fresh).await.contains("INSERT"));
            fresh.set_zero_linger().unwrap();
            drop(fresh);

            let (mut last, _) = listener.accept().await.unwrap();
            assert!(read_request(&mut last).await.ends_with("SELECT 3"));
            last.set_zero_linger().unwrap();
            drop(last);
            assert!(tokio::time::timeout(Duration::from_millis(200), listener.accept()).await.is_err());
        });
        client.select("SELECT 1", &[]).await.unwrap();
        let body = client.select("SELECT {p0:String}", &[("p0".into(), "a b".into())]).await.unwrap();
        assert_eq!(body, "ok");
        assert!(client.insert_json_each_row("events", "{}").await.is_err());
        assert!(client.select("SELECT 3", &[]).await.is_err());
        server.await.unwrap();
    }

    #[tokio::test]
    async fn only_a_read_only_setting_keeps_the_replay() {
        for (key, value, replayed) in [
            ("readonly", "1", true),
            ("readonly", "2", true),
            ("readonly", "0", false),
            ("readonly", "20", false),
            ("max_threads", "1", false),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let client = Client::from_dsn(&format!("clickhouse://{}", listener.local_addr().unwrap()))
                .unwrap()
                .with_setting(key, value);
            let server = tokio::spawn(async move {
                let (mut reused, _) = listener.accept().await.unwrap();
                read_request(&mut reused).await;
                reused.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").await.unwrap();
                let read = read_request(&mut reused).await;
                assert!(read.starts_with(&format!("POST /?param_p0=a%20b&{key}={value} ")), "{read}");
                reused.set_zero_linger().unwrap();
                drop(reused);
                let Ok(second) = tokio::time::timeout(Duration::from_millis(200), listener.accept()).await else {
                    return false;
                };
                let (mut fresh, _) = second.unwrap();
                assert_eq!(read_request(&mut fresh).await, read);
                fresh.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").await.unwrap();
                true
            });
            client.select("SELECT 1", &[]).await.unwrap();
            let answer = client.select("SELECT {p0:String}", &[("p0".into(), "a b".into())]).await;
            assert_eq!(server.await.unwrap(), replayed, "{key}={value}");
            assert_eq!(answer.ok().as_deref(), replayed.then_some(b"ok".as_slice()), "{key}={value}");
        }
    }

    /// Serves connections in order: each is answered `answers` times, then closed cleanly after
    /// one more request, `partial` being what it still sends. Returns the requests per connection.
    async fn closing(connections: &'static [(usize, &'static str)]) -> (Client, Arc<Mutex<Vec<usize>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = Client::from_dsn(&format!("clickhouse://{}", listener.local_addr().unwrap())).unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let counts = seen.clone();
        tokio::spawn(async move {
            let mut connections = connections.iter();
            while let Ok((mut socket, _)) = listener.accept().await {
                let (answers, partial) = connections.next().copied().unwrap_or((0, ""));
                let index = {
                    let mut counts = counts.lock().unwrap();
                    counts.push(0);
                    counts.len() - 1
                };
                for request in 0..=answers {
                    read_request(&mut socket).await;
                    counts.lock().unwrap()[index] += 1;
                    let answer =
                        if request < answers { "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok" } else { partial };
                    socket.write_all(answer.as_bytes()).await.unwrap();
                }
            }
        });
        (client, seen)
    }

    #[tokio::test]
    async fn only_a_read_closed_on_a_reused_socket_is_replayed() {
        // The reused connection closes, the new one answers.
        let (client, seen) = closing(&[(1, ""), (1, "")]).await;
        client.select("SELECT 1", &[]).await.unwrap();
        assert_eq!(client.select("SELECT 2", &[]).await.unwrap(), "ok");
        assert_eq!(*seen.lock().unwrap(), [2, 1]);

        // Headers cut off halfway are no answer yet either.
        let (client, seen) = closing(&[(1, "HTTP/1.1 200 OK\r\nContent-"), (1, "")]).await;
        client.select("SELECT 1", &[]).await.unwrap();
        assert_eq!(client.select("SELECT 2", &[]).await.unwrap(), "ok");
        assert_eq!(*seen.lock().unwrap(), [2, 1]);

        // Both close: there is no third try.
        let (client, seen) = closing(&[(1, "")]).await;
        client.select("SELECT 1", &[]).await.unwrap();
        assert!(matches!(client.select("SELECT 2", &[]).await, Err(Error::Http(_))));
        assert_eq!(*seen.lock().unwrap(), [2, 1]);

        // A new connection that closes is an error.
        let (client, seen) = closing(&[]).await;
        assert!(matches!(client.select("SELECT 1", &[]).await, Err(Error::Http(_))));
        assert_eq!(*seen.lock().unwrap(), [1]);

        // So is a write, and an answer cut off in its body.
        let (client, seen) = closing(&[(1, "")]).await;
        client.select("SELECT 1", &[]).await.unwrap();
        assert!(client.insert_json_each_row("events", "{}").await.is_err());
        assert_eq!(*seen.lock().unwrap(), [2]);
        let (client, seen) = closing(&[(1, "HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nok")]).await;
        client.select("SELECT 1", &[]).await.unwrap();
        assert!(matches!(client.select("SELECT 2", &[]).await, Err(Error::Http(_))));
        assert_eq!(*seen.lock().unwrap(), [2]);
    }

    #[tokio::test]
    async fn a_select_body_with_sql_in_the_url_is_sent_once() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = Client::from_dsn(&format!("clickhouse://{}", listener.local_addr().unwrap())).unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            read_request(&mut socket).await;
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").await.unwrap();
            let request = read_request(&mut socket).await;
            assert!(request.starts_with("POST /?query=INSERT%20INTO%20events "));
            assert!(request.ends_with("SELECT 2"));
            socket.set_zero_linger().unwrap();
            drop(socket);
            assert!(tokio::time::timeout(Duration::from_millis(200), listener.accept()).await.is_err());
        });
        client.select("SELECT 1", &[]).await.unwrap();
        let split = client.with_setting("query", "INSERT INTO events");
        assert!(split.select("SELECT 2", &[]).await.is_err());
        server.await.unwrap();
    }

    #[tokio::test]
    async fn select_sends_the_sql_as_body_and_binds_parameters() {
        let (port, requests) = server(&[200, 500]).await;
        let client = Client::from_dsn(&format!("clickhouse://appwrite:secret@127.0.0.1:{port}/appwrite")).unwrap();
        let params = [("p0".to_owned(), "a b".to_owned())];
        client.select("SELECT {p0:String} FORMAT JSON", &params).await.unwrap();
        {
            let requests = requests.lock().unwrap();
            let request = &requests[0];
            let request_line = request.lines().next().unwrap();
            assert!(request_line.starts_with("POST /?param_p0=a%20b "), "{request_line}");
            assert!(request.contains("x-clickhouse-database: appwrite\r\n"), "{request}");
            assert!(request.ends_with("\r\n\r\nSELECT {p0:String} FORMAT JSON"), "{request}");
        }
        let error = client.select("SELECT 1", &[]).await.unwrap_err();
        assert!(matches!(error, Error::Server { status: 500, .. }), "{error:?}");
    }

    #[tokio::test]
    async fn insert_sparse_sends_columnless_query_and_heterogeneous_rows() {
        let (port, requests) = server(&[200]).await;
        let client = Client::from_dsn(&format!("clickhouse://appwrite:secret@127.0.0.1:{port}/analytics"))
            .unwrap()
            .with_setting("async_insert", "0");

        let mut first = Array::default();
        first.set("id".into(), Value::Int(1));
        first.set("is_bot".into(), Value::Int(0));

        let mut second = Array::default();
        second.set("id".into(), Value::Int(2));
        second.set("city".into(), "Berlin".into());

        client.insert_sparse("analytics_events", [Value::Array(first), Value::Array(second)]).await.unwrap();

        let requests = requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        let request_line = request.lines().next().unwrap();
        assert!(
            request_line.contains("query=INSERT%20INTO%20%60analytics_events%60%20FORMAT%20JSONEachRow"),
            "{request_line}"
        );
        assert!(request_line.contains("&async_insert=0 "), "{request_line}");
        assert!(
            request.contains("x-clickhouse-database: analytics\r\n")
                || request.contains("X-ClickHouse-Database: analytics\r\n")
        );
        assert!(
            request.contains("x-clickhouse-user: appwrite\r\n") || request.contains("X-ClickHouse-User: appwrite\r\n")
        );
        assert!(request.contains("x-clickhouse-key: secret\r\n") || request.contains("X-ClickHouse-Key: secret\r\n"));
        assert!(request.ends_with("{\"id\":1,\"is_bot\":0}\n{\"id\":2,\"city\":\"Berlin\"}"), "{request}");
    }

    #[tokio::test]
    async fn insert_fixed_schema_sends_columns_from_first_row() {
        let (port, requests) = server(&[200]).await;
        let client = Client::from_dsn(&format!("http://appwrite:secret@127.0.0.1:{port}/appwrite"))
            .unwrap()
            .with_setting("async_insert", "0");

        let mut row = Array::default();
        row.set("projectId".into(), "p1".into());
        row.set("id".into(), "e1".into());

        client.insert("appwrite.executions", [Value::Array(row)], Vec::new()).await.unwrap();

        let request = &requests.lock().unwrap()[0];
        let request_line = request.lines().next().unwrap();
        assert!(
            request_line.contains(
                "query=INSERT%20INTO%20%60appwrite%60.%60executions%60%20%28%60projectId%60%2C%20%60id%60%29%20FORMAT%20JSONEachRow"
            ),
            "{request_line}"
        );
        assert!(request.ends_with("{\"projectId\":\"p1\",\"id\":\"e1\"}"), "{request}");
    }

    #[tokio::test]
    async fn failed_insert_retries_with_same_body_and_deduplicate_settings() {
        let (port, requests) = server(&[503, 500, 200]).await;
        let client = Client::from_dsn(&format!("clickhouse://default:secret@127.0.0.1:{port}/appwrite"))
            .unwrap()
            .with_deduplicate()
            .with_retries([Duration::from_millis(10), Duration::from_millis(20)]);

        client.insert_json_each_row("t", "{\"a\":1}\n").await.unwrap();

        let requests = requests.lock().unwrap();
        assert_eq!(requests.len(), 3);
        for request in requests.iter() {
            assert!(request.contains("insert_deduplicate=1"), "{request}");
            assert!(request.contains("deduplicate_blocks_in_dependent_materialized_views=1"), "{request}");
            assert!(request.ends_with("{\"a\":1}\n"), "{request}");
        }
    }

    #[tokio::test]
    async fn refused_rows_are_not_retried() {
        let (port, requests) = server(&[400]).await;
        let client = Client::from_dsn(&format!("clickhouse://default:secret@127.0.0.1:{port}/appwrite"))
            .unwrap()
            .with_retries([Duration::from_millis(10)]);

        let error = client.insert_json_each_row("t", "bad").await.unwrap_err();
        assert!(error.is_bad_request());
        assert!(error.is_client_error());
        assert_eq!(error.status(), Some(400));
        assert_eq!(requests.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn slow_server_times_out() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (_socket, _) = listener.accept().await.unwrap();
            tokio::time::sleep(Duration::from_secs(5)).await;
        });

        let client = Client::from_dsn(&format!("clickhouse://default:secret@127.0.0.1:{port}/appwrite"))
            .unwrap()
            .with_timeout(Duration::from_millis(50));

        let error = client.insert_json_each_row("t", "{}\n").await.unwrap_err();
        assert!(matches!(error, Error::Timeout(_)));
    }

    #[tokio::test]
    async fn stalled_success_body_does_not_hang_or_retry() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::new(Mutex::new(0usize));
        let seen = requests.clone();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let seen = seen.clone();
                tokio::spawn(async move {
                    let _ = read_request(&mut socket).await;
                    *seen.lock().unwrap() += 1;
                    socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n").await.unwrap();
                    tokio::time::sleep(Duration::from_secs(5)).await;
                });
            }
        });

        let client = Client::from_dsn(&format!("clickhouse://default:secret@127.0.0.1:{port}/appwrite"))
            .unwrap()
            .with_timeout(Duration::from_millis(50))
            .with_retries([Duration::from_millis(10)]);

        let result = tokio::time::timeout(Duration::from_secs(1), client.insert_json_each_row("t", "{}\n")).await;
        assert!(matches!(result, Ok(Ok(()))));
        assert_eq!(*requests.lock().unwrap(), 1);
    }
}
