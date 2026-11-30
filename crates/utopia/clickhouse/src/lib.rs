//! Async ClickHouse HTTP client for bulk inserts, built on [`utopia_dsn`] and [`utopia_query`].
//!
//! Connects from a `clickhouse://`, `http://`, or `https://` DSN (with optional `?secure=true`),
//! compiles `INSERT ... FORMAT ...` envelopes and bodies through [`utopia_query::builder::ClickHouse`],
//! and ships them over HTTP/1.1 (or TLS via rustls + WebPKI roots) with configurable timeouts,
//! keep-alive idle limits, ClickHouse HTTP settings, and deduplicated retries.

#![warn(missing_docs)]

use std::error::Error as StdError;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper_rustls::HttpsConnector;
use hyper_util::client::legacy::Client as HyperClient;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::{TokioExecutor, TokioTimer};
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

type Transport = HyperClient<HttpsConnector<HttpConnector>, Full<Bytes>>;

/// An async ClickHouse HTTP client.
#[derive(Clone)]
pub struct Client {
    http: Transport,
    base_url: String,
    user: String,
    password: String,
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

        Ok(Self {
            http: build_transport(DEFAULT_IDLE_TIMEOUT)?,
            base_url: format!("{}://{authority_host}:{port}/", if secure { "https" } else { "http" }),
            user,
            password,
            database,
            timeout: DEFAULT_TIMEOUT,
            retries: Vec::new(),
            settings: Vec::new(),
        })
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
        self
    }

    /// Sets the idle keep-alive timeout for pooled connections (default: [`DEFAULT_IDLE_TIMEOUT`]).
    pub fn with_idle_timeout(mut self, idle: Duration) -> Result<Self> {
        self.http = build_transport(idle)?;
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

    async fn send_with_retries(&self, sql: &str, content_type: &str, body: Bytes) -> Result<()> {
        for wait in &self.retries {
            match self.send_once(sql, content_type, body.clone()).await {
                Err(error) if !error.is_client_error() => tokio::time::sleep(*wait).await,
                result => return result,
            }
        }
        self.send_once(sql, content_type, body).await
    }

    async fn send_once(&self, sql: &str, content_type: &str, body: Bytes) -> Result<()> {
        let uri = self.build_uri(sql);
        let request = hyper::Request::builder()
            .method(hyper::Method::POST)
            .uri(uri)
            .header(hyper::header::CONTENT_TYPE, content_type)
            .header("X-ClickHouse-Database", self.database())
            .header("X-ClickHouse-User", &self.user)
            .header("X-ClickHouse-Key", &self.password)
            .body(Full::new(body))
            .map_err(|error| Error::Http(cause(&error)))?;

        let deadline = tokio::time::Instant::now() + self.timeout;
        let response = tokio::time::timeout_at(deadline, self.http.request(request))
            .await
            .map_err(|_| Error::Timeout(self.timeout))?
            .map_err(|error| Error::Http(cause(&error)))?;

        let status = response.status();
        if status.is_success() {
            // Drain best-effort within the attempt deadline so hyper can reuse the connection
            // without hanging on a stalled body or retrying an already-acknowledged 2xx insert.
            let _ = tokio::time::timeout_at(deadline, response.into_body().collect()).await;
            return Ok(());
        }
        let body = tokio::time::timeout_at(deadline, response.into_body().collect())
            .await
            .ok()
            .and_then(|collected| collected.ok())
            .map(|collected| String::from_utf8_lossy(&collected.to_bytes()).into_owned())
            .unwrap_or_default();
        Err(Error::Server { status: status.as_u16(), body })
    }

    fn build_uri(&self, sql: &str) -> String {
        let mut uri = String::with_capacity(self.base_url.len() + sql.len() * 2 + 32);
        uri.push_str(&self.base_url);
        uri.push_str("?query=");
        percent_encode(sql, &mut uri);
        for (key, value) in &self.settings {
            uri.push('&');
            percent_encode(key, &mut uri);
            uri.push('=');
            percent_encode(value, &mut uri);
        }
        uri
    }
}

fn build_transport(idle: Duration) -> Result<Transport> {
    let mut http = HttpConnector::new();
    http.enforce_http(false);
    let https = hyper_rustls::HttpsConnectorBuilder::new()
        .with_provider_and_webpki_roots(rustls::crypto::ring::default_provider())
        .map_err(|error| Error::Http(cause(&error)))?
        .https_or_http()
        .enable_http1()
        .wrap_connector(http);
    Ok(HyperClient::builder(TokioExecutor::new()).pool_timer(TokioTimer::new()).pool_idle_timeout(idle).build(https))
}

/// `/^[A-Za-z_][A-Za-z0-9_]*$/`: safe unquoted ClickHouse database identifier.
fn is_identifier(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(|first: char| first.is_ascii_digit())
        && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// RFC 3986 percent-encoding for URL query keys and values.
fn percent_encode(input: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for &byte in input.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
    }
}

fn cause(error: &dyn StdError) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(error) = source {
        text = format!("{text}: {error}");
        source = error.source();
    }
    text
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
        assert_eq!(secure.password, "p");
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
