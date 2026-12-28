//! [`Client`]: lookups against a geo service over HTTP, for a database too large to embed.
//!
//! Queries `GET {endpoint}/ips/{ip}` through [`utopia_client::Client`] with optional bearer
//! authentication, caches found records in a bounded LRU cache, and leaves misses uncached so
//! transient timeouts retry on the next lookup. A failed lookup is logged by its kind.

use std::collections::{HashMap, HashSet};
use std::num::NonZeroUsize;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use futures_util::{StreamExt, stream};
use lru::LruCache;
use serde_json::{Map, Value};
use utopia_client::{Client as HttpClient, Error as HttpError, StatusCode};

use crate::Record;

/// Default per-lookup HTTP timeout.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_millis(500);

/// Default maximum number of concurrent lookups in [`Client::locate`].
pub const DEFAULT_CONCURRENCY: usize = 32;

/// Default number of resolved IP records kept in the LRU cache.
pub const DEFAULT_CACHE_SIZE: usize = 10_000;

/// Default idle keep-alive timeout for pooled HTTP connections.
pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(5);

/// How often a [`Client`] logs a failed lookup of one [`Failure`] at most: a service that is down
/// fails every lookup.
const FAILURE_LOG_INTERVAL: Duration = Duration::from_secs(60);

/// Result alias for [`Error`].
pub type Result<T> = std::result::Result<T, Error>;

/// Failures returned when constructing a [`Client`].
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The configured geo service endpoint is missing or invalid.
    #[error("Invalid geo endpoint: {0}")]
    InvalidEndpoint(String),
    /// The HTTP/TLS transport could not be initialized.
    #[error("Geo HTTP transport setup failed: {0}")]
    Http(String),
}

impl Record {
    /// Parses a geo service JSON object into a typed [`Record`].
    ///
    /// Returns `None` if `value` is not a non-empty JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        let map = value.as_object().filter(|object| !object.is_empty())?;
        Some(Self::from_map(map))
    }

    /// Parses a geo service JSON object map into a typed [`Record`].
    pub fn from_map(record: &Map<String, Value>) -> Self {
        let country_code = match record.get("countryCode").and_then(Value::as_str) {
            Some(code) if code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_alphabetic()) => {
                Some(code.to_ascii_lowercase())
            }
            _ => None,
        };
        let continent_code = match record.get("continentCode").and_then(Value::as_str) {
            Some("--" | "") | None => None,
            Some(code) => Some(code.to_string()),
        };
        let city = match record.get("city") {
            Some(Value::Object(names)) => scalar(names.get("en")),
            Some(Value::String(city)) if !city.is_empty() => Some(city.clone()),
            _ => None,
        };
        let subdivisions = record
            .get("subdivisions")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| match item {
                        Value::String(name) => Some(name.as_str()),
                        Value::Object(object) => object
                            .get("names")
                            .and_then(|names| names.get("en"))
                            .or_else(|| object.get("en"))
                            .or_else(|| object.get("iso_code"))
                            .and_then(Value::as_str),
                        _ => None,
                    })
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();

        let connection_type = scalar(record.get("connection")).or_else(|| scalar(record.get("connectionType")));
        let connection_usage_type = record
            .get("user")
            .filter(|value| !value.is_null())
            .or_else(|| record.get("type"))
            .or_else(|| record.get("connectionUsageType"))
            .and_then(|value| scalar(Some(value)));
        let connection_organization =
            scalar(record.get("organization")).or_else(|| scalar(record.get("connectionOrganization")));

        Self {
            country_code,
            continent_code,
            city,
            subdivisions,
            postal_code: scalar(record.get("postalCode")),
            latitude: degrees(record.get("latitude")),
            longitude: degrees(record.get("longitude")),
            time_zone: scalar(record.get("timeZone")),
            weather_code: scalar(record.get("weatherCode")),
            isp: scalar(record.get("isp")),
            autonomous_system_number: scalar(record.get("autonomousSystemNumber")),
            autonomous_system_organization: scalar(record.get("autonomousSystemOrganization")),
            connection_type,
            connection_usage_type,
            connection_organization,
        }
    }
}

/// Why a lookup has no record. A `200` for an address the service does not know is none of them.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Failure {
    /// The address can't stand in the request's path.
    Address,
    /// The request could not be built, as with a token no header can carry.
    Request,
    /// No answer in time.
    Timeout,
    /// No usable HTTP answer: name resolution, connection, TLS or protocol.
    Connection,
    /// The service answered with this status.
    Status(StatusCode),
    /// A `200` whose body is not a JSON object.
    Body,
}

impl Failure {
    fn kind(self) -> &'static str {
        match self {
            Self::Address => "address",
            Self::Request => "request",
            Self::Timeout => "timeout",
            Self::Connection => "connection",
            Self::Status(_) => "status",
            Self::Body => "body",
        }
    }
}

impl From<HttpError> for Failure {
    fn from(error: HttpError) -> Self {
        match error {
            HttpError::Timeout(_) => Self::Timeout,
            HttpError::InvalidUri(_) | HttpError::InvalidRequest(_) => Self::Request,
            _ => Self::Connection,
        }
    }
}

/// When each kind of [`Failure`] was last logged, and how many were not since.
#[derive(Default)]
struct Failures(HashMap<&'static str, (Instant, u64)>);

impl Failures {
    /// Counts a failure of `kind` at `now`: how many the log left out since its last line when
    /// this one may be written, `None` when it may not.
    fn admit(&mut self, kind: &'static str, now: Instant) -> Option<u64> {
        match self.0.get_mut(kind) {
            Some((logged, dropped)) if now.saturating_duration_since(*logged) < FAILURE_LOG_INTERVAL => {
                *dropped += 1;
                None
            }
            Some((logged, dropped)) => {
                *logged = now;
                Some(std::mem::take(dropped))
            }
            None => {
                self.0.insert(kind, (now, 0));
                Some(0)
            }
        }
    }
}

/// An async IP geolocation HTTP client with an in-process LRU cache.
pub struct Client {
    http: HttpClient,
    base_url: String,
    token: String,
    timeout: Duration,
    concurrency: usize,
    cache: Option<Mutex<LruCache<String, Record>>>,
    failures: Mutex<Failures>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("concurrency", &self.concurrency)
            .field("cached", &self.cache.is_some())
            .finish()
    }
}

impl Client {
    /// Creates a client targeting `endpoint` (for example `"http://geo/v1"`).
    ///
    /// Lookups request `GET {endpoint}/ips/{ip}`.
    pub fn new(endpoint: impl Into<String>) -> Result<Self> {
        let base_url = endpoint.into().trim_end_matches('/').to_string();
        let http = HttpClient::new()
            .with_base_uri(&base_url)
            .map_err(|_| Error::InvalidEndpoint(base_url.clone()))?
            .with_timeout(DEFAULT_TIMEOUT)
            .with_pool_idle_timeout(DEFAULT_IDLE_TIMEOUT);
        Ok(Self {
            http,
            base_url,
            token: String::new(),
            timeout: DEFAULT_TIMEOUT,
            concurrency: DEFAULT_CONCURRENCY,
            cache: NonZeroUsize::new(DEFAULT_CACHE_SIZE).map(|cap| Mutex::new(LruCache::new(cap))),
            failures: Mutex::default(),
        })
    }

    /// Sets the bearer token sent in the `Authorization` header.
    pub fn with_token(mut self, token: impl Into<String>) -> Self {
        self.token = token.into();
        self
    }

    /// Sets the per-lookup HTTP timeout (default: [`DEFAULT_TIMEOUT`]).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self.http = self.http.with_timeout(timeout);
        self
    }

    /// Sets the maximum concurrent lookups in [`Self::locate`] (default: [`DEFAULT_CONCURRENCY`]).
    pub fn with_concurrency(mut self, concurrency: usize) -> Self {
        self.concurrency = concurrency.max(1);
        self
    }

    /// Sets the LRU cache capacity (default: [`DEFAULT_CACHE_SIZE`]). Passing `0` disables caching.
    pub fn with_cache_size(mut self, size: usize) -> Self {
        self.cache = NonZeroUsize::new(size).map(|cap| Mutex::new(LruCache::new(cap)));
        self
    }

    /// Resolves a single IP address, using the LRU cache when enabled.
    ///
    /// Returns `None` on empty input, non-200 status, timeout, or invalid JSON; misses are not
    /// cached so transient failures retry on later lookups.
    pub async fn lookup(&self, ip: &str) -> Option<Record> {
        if ip.is_empty() {
            return None;
        }
        if let Some(cache) = &self.cache
            && let Some(record) = cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(ip).cloned()
        {
            return Some(record);
        }
        let record = self.fetch(ip).await?;
        if let Some(cache) = &self.cache {
            cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).put(ip.to_string(), record.clone());
        }
        Some(record)
    }

    /// Resolves each distinct non-empty IP address once, serving hits from the cache and fetching
    /// misses concurrently.
    pub async fn locate<'a>(&self, ips: impl IntoIterator<Item = &'a str>) -> HashMap<String, Record> {
        let ips: HashSet<&str> = ips.into_iter().filter(|ip| !ip.is_empty()).collect();
        let mut located = HashMap::new();
        let mut missing = Vec::new();
        if let Some(cache) = &self.cache {
            let mut cache = cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            for ip in ips {
                match cache.get(ip) {
                    Some(record) => drop(located.insert(ip.to_string(), record.clone())),
                    None => missing.push(ip),
                }
            }
        } else {
            missing.extend(ips);
        }

        let found: Vec<(&str, Record)> = stream::iter(missing)
            .map(|ip| async move { (ip, self.fetch(ip).await) })
            .buffer_unordered(self.concurrency)
            .filter_map(|(ip, record)| async move { record.map(|record| (ip, record)) })
            .collect()
            .await;

        if let Some(cache) = &self.cache {
            let mut cache = cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            for (ip, record) in found {
                cache.put(ip.to_string(), record.clone());
                located.insert(ip.to_string(), record);
            }
        } else {
            for (ip, record) in found {
                located.insert(ip.to_string(), record);
            }
        }
        located
    }

    async fn fetch(&self, ip: &str) -> Option<Record> {
        match self.request(ip).await {
            Ok(record) => record,
            Err(failure) => {
                self.log(failure);
                None
            }
        }
    }

    /// The service's record of `ip`, `None` for an empty one.
    async fn request(&self, ip: &str) -> std::result::Result<Option<Record>, Failure> {
        if ip.is_empty() || ip == "." || ip == ".." || ip.contains(['/', '?', '#', '\\']) {
            return Err(Failure::Address);
        }
        let mut request = self.http.get(format!("ips/{ip}"));
        if !self.token.is_empty() {
            request = request.bearer_auth(&self.token);
        }
        let response = request.send().await?;
        if response.status() != StatusCode::OK {
            return Err(Failure::Status(response.status()));
        }
        let value: Value = serde_json::from_slice(response.body()).map_err(|_| Failure::Body)?;
        if !value.is_object() {
            return Err(Failure::Body);
        }
        Ok(Record::from_json(&value))
    }

    /// Logs `failure` by its kind, never the address, the token, the body or the error's text,
    /// which can hold the address: a line each [`FAILURE_LOG_INTERVAL`] for each kind, with how
    /// many it left out since the last one.
    fn log(&self, failure: Failure) {
        let kind = failure.kind();
        let admitted =
            self.failures.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).admit(kind, Instant::now());
        let Some(dropped) = admitted else { return };
        match failure {
            Failure::Status(status) => {
                tracing::warn!(kind, status = status.as_u16(), dropped, "geo lookup failed")
            }
            _ => tracing::warn!(kind, dropped, "geo lookup failed"),
        }
    }
}

fn scalar(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::String(text)) if !text.is_empty() => Some(text.clone()),
        Some(Value::Number(number)) => Some(match number.as_i64() {
            Some(int) => int.to_string(),
            None => number.as_f64().unwrap_or(0.0).to_string(),
        }),
        Some(Value::Bool(true)) => Some("1".to_string()),
        _ => None,
    }
}

fn degrees(value: Option<&Value>) -> Option<f64> {
    match value {
        Some(Value::Number(number)) => number.as_f64(),
        Some(Value::String(text)) => text.trim().parse::<f64>().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    #[test]
    fn record_parses_full_geo_payload() {
        let payload = json!({
            "countryCode": "DE",
            "city": {"en": "Berlin"},
            "continentCode": "EU",
            "subdivisions": [{"iso_code": "BE", "names": {"en": "Land Berlin"}}, "Mitte"],
            "postalCode": "10115",
            "latitude": 52.0,
            "longitude": "13.405",
            "timeZone": "Europe/Berlin",
            "autonomousSystemNumber": 3320,
            "autonomousSystemOrganization": "Deutsche Telekom",
            "connection": "Cable/DSL",
            "user": null,
            "type": "residential",
            "organization": "Example Org",
        });

        let record = Record::from_json(&payload).unwrap();

        assert_eq!(record.country_code.as_deref(), Some("de"));
        assert_eq!(record.continent_code.as_deref(), Some("EU"));
        assert_eq!(record.city.as_deref(), Some("Berlin"));
        assert_eq!(record.subdivisions, ["Land Berlin", "Mitte"]);
        assert_eq!(record.postal_code.as_deref(), Some("10115"));
        assert_eq!(record.latitude, Some(52.0));
        assert_eq!(record.longitude, Some(13.405));
        assert_eq!(record.time_zone.as_deref(), Some("Europe/Berlin"));
        assert_eq!(record.autonomous_system_number.as_deref(), Some("3320"));
        assert_eq!(record.autonomous_system_organization.as_deref(), Some("Deutsche Telekom"));
        assert_eq!(record.connection_type.as_deref(), Some("Cable/DSL"));
        assert_eq!(record.connection_usage_type.as_deref(), Some("residential"));
        assert_eq!(record.connection_organization.as_deref(), Some("Example Org"));
        assert_eq!(record.isp, None);
    }

    #[test]
    fn unknown_sentinels_become_none() {
        let payload = json!({"countryCode": "--", "continentCode": "--"});
        let record = Record::from_json(&payload).unwrap();

        assert_eq!(record.country_code, None);
        assert_eq!(record.continent_code, None);
        assert_eq!(Record::from_json(&json!({})), None);
    }

    #[tokio::test]
    async fn found_records_are_cached_and_misses_asked_again() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = requests.clone();
        tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut buffer = [0; 4096];
                let read = socket.read(&mut buffer).await.unwrap();
                let request = String::from_utf8_lossy(&buffer[..read]).into_owned();
                let path = request.split(' ').nth(1).unwrap_or_default().to_string();
                let (status, body) = if path == "/v1/ips/1.1.1.1" {
                    ("200 OK", r#"{"countryCode":"AU","isp":"Cloudflare"}"#)
                } else {
                    ("404 Not Found", "")
                };
                seen.lock().unwrap().push((path, request));
                let response =
                    format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                socket.write_all(response.as_bytes()).await.unwrap();
            }
        });

        let client = Client::new(format!("http://127.0.0.1:{port}/v1/")).unwrap().with_token("secret");

        let located = client.locate(["1.1.1.1", "10.0.0.1", "10.0.0.1", ""]).await;
        let again = client.locate(["1.1.1.1", "10.0.0.1"]).await;
        let single = client.lookup("1.1.1.1").await.unwrap();

        assert_eq!(located.len(), 1);
        assert_eq!(located["1.1.1.1"].country_code.as_deref(), Some("au"));
        assert_eq!(located["1.1.1.1"].isp.as_deref(), Some("Cloudflare"));
        assert_eq!(again, located);
        assert_eq!(single, located["1.1.1.1"]);

        let entries = requests.lock().unwrap();
        assert!(entries.iter().all(|(_, raw)| raw.contains("authorization: Bearer secret\r\n")));
        let mut paths: Vec<&str> = entries.iter().map(|(path, _)| path.as_str()).collect();
        paths.sort();
        assert_eq!(paths, ["/v1/ips/1.1.1.1", "/v1/ips/10.0.0.1", "/v1/ips/10.0.0.1"]);
    }

    #[tokio::test]
    async fn stalled_non_ok_body_times_out() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buffer = [0; 4096];
            let _ = socket.read(&mut buffer).await;
            socket.write_all(b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 10\r\n\r\n").await.unwrap();
            tokio::time::sleep(Duration::from_secs(5)).await;
        });

        let client =
            Client::new(format!("http://127.0.0.1:{port}/v1")).unwrap().with_timeout(Duration::from_millis(50));

        let result = tokio::time::timeout(Duration::from_secs(1), client.lookup("1.1.1.1")).await;
        assert_eq!(result, Ok(None));
    }

    /// The lines `lookups` write to the log.
    async fn logged(lookups: impl Future<Output = ()>) -> Vec<String> {
        #[derive(Clone, Default)]
        struct Log(Arc<Mutex<Vec<u8>>>);
        impl std::io::Write for Log {
            fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(data);
                Ok(data.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let log = Log::default();
        let writer = log.clone();
        let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
        let guard = tracing::subscriber::set_default(subscriber);
        lookups.await;
        drop(guard);
        let lines = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
        lines.lines().map(str::to_string).collect()
    }

    /// A client of a service that answers every request with `answer`, or never when it is empty.
    async fn answering(answer: &'static str) -> Client {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    let _ = socket.read(&mut [0; 4096]).await;
                    if answer.is_empty() {
                        tokio::time::sleep(Duration::from_secs(5)).await;
                    }
                    let _ = socket.write_all(answer.as_bytes()).await;
                });
            }
        });
        Client::new(format!("http://127.0.0.1:{port}/v1")).unwrap().with_token("secret")
    }

    #[tokio::test]
    async fn a_failed_lookup_logs_its_kind_alone() {
        let refused = {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            Client::new(format!("http://{}/v1", listener.local_addr().unwrap())).unwrap().with_token("secret")
        };
        let unauthorized = "HTTP/1.1 401 Unauthorized\r\nContent-Length: 7\r\nConnection: close\r\n\r\n1.1.1.1";
        let garbled = "HTTP/1.1 200 OK\r\nContent-Length: 7\r\nConnection: close\r\n\r\n1.1.1.1";
        let list = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n[]";
        let cases = [
            (answering(unauthorized).await, "1.1.1.1", "kind=\"status\" status=401 dropped=0"),
            (answering(garbled).await, "1.1.1.1", "kind=\"body\" dropped=0"),
            (answering(list).await, "1.1.1.1", "kind=\"body\" dropped=0"),
            (answering("").await.with_timeout(Duration::from_millis(50)), "1.1.1.1", "kind=\"timeout\" dropped=0"),
            (refused, "1.1.1.1", "kind=\"connection\" dropped=0"),
            (answering(garbled).await.with_token("secret\n"), "1.1.1.1", "kind=\"request\" dropped=0"),
            (answering(garbled).await, "1.1.1.1/../2", "kind=\"address\" dropped=0"),
        ];

        for (client, ip, expected) in cases {
            let lines = logged(async { assert_eq!(client.lookup(ip).await, None) }).await;

            assert_eq!(lines.len(), 1, "{expected}: {lines:?}");
            assert!(lines[0].contains(" WARN "), "{}", lines[0]);
            assert!(lines[0].ends_with(&format!("geo lookup failed {expected}")), "{}", lines[0]);
            assert!(!lines[0].contains("1.1.1.1") && !lines[0].contains("secret"), "{}", lines[0]);
        }
    }

    #[tokio::test]
    async fn an_unknown_address_is_no_failure() {
        let unknown = "HTTP/1.1 200 OK\r\nContent-Length: 20\r\nConnection: close\r\n\r\n{\"countryCode\":\"--\"}";
        let empty = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}";
        let (unknown, empty) = (answering(unknown).await, answering(empty).await);

        let lines = logged(async {
            assert_eq!(unknown.lookup("10.0.0.1").await.unwrap().country_code, None);
            assert_eq!(empty.lookup("10.0.0.1").await, None);
        })
        .await;

        assert!(lines.is_empty(), "{lines:?}");
    }

    #[tokio::test]
    async fn a_flood_of_failures_logs_one_line_and_then_how_many_it_left_out() {
        let client =
            answering("HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
        let ips: Vec<String> = (0..50).map(|last| format!("1.1.1.{last}")).collect();

        let lines = logged(async { drop(client.locate(ips.iter().map(String::as_str)).await) }).await;
        assert_eq!(lines.len(), 1, "{lines:?}");

        let mut failures = client.failures.lock().unwrap();
        let later = Instant::now() + FAILURE_LOG_INTERVAL;
        assert_eq!(failures.admit("timeout", Instant::now()), Some(0));
        assert_eq!(failures.admit("status", later), Some(49));
        assert_eq!(failures.admit("status", later), None);
        assert_eq!(failures.admit("status", later + FAILURE_LOG_INTERVAL), Some(1));
    }
}
