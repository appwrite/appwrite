//! Async IP geolocation HTTP client with bounded LRU caching and typed [`Record`]s.
//!
//! Queries `GET {endpoint}/ips/{ip}` over HTTP/1.1 (or TLS via rustls + WebPKI roots) with
//! optional bearer authentication, caches found records in a bounded LRU cache, and leaves
//! misses uncached so transient timeouts retry on the next lookup.

#![warn(missing_docs)]

use std::collections::{HashMap, HashSet};
use std::error::Error as StdError;
use std::num::NonZeroUsize;
use std::sync::Mutex;
use std::time::Duration;

use bytes::Bytes;
use futures_util::{StreamExt, stream};
use http_body_util::{BodyExt, Full};
use hyper_rustls::HttpsConnector;
use hyper_util::client::legacy::Client as HyperClient;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::{TokioExecutor, TokioTimer};
use lru::LruCache;
use serde_json::{Map, Value};

/// Default per-lookup HTTP timeout.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_millis(500);

/// Default maximum number of concurrent lookups in [`Client::locate`].
pub const DEFAULT_CONCURRENCY: usize = 32;

/// Default number of resolved IP records kept in the LRU cache.
pub const DEFAULT_CACHE_SIZE: usize = 10_000;

/// Default idle keep-alive timeout for pooled HTTP connections.
pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(5);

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

/// Geolocation metadata resolved for an IP address.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Record {
    /// Two-letter ISO 3166-1 alpha-2 country code (lowercased), when known.
    pub country_code: Option<String>,
    /// Two-letter continent code (for example `"EU"`), when known.
    pub continent_code: Option<String>,
    /// English city name, when known.
    pub city: Option<String>,
    /// Administrative subdivisions ordered largest to smallest (English name, falling back to ISO code).
    pub subdivisions: Vec<String>,
    /// Postal or ZIP code.
    pub postal_code: Option<String>,
    /// Latitude in decimal degrees.
    pub latitude: Option<f64>,
    /// Longitude in decimal degrees.
    pub longitude: Option<f64>,
    /// IANA time zone (for example `"Europe/Berlin"`).
    pub time_zone: Option<String>,
    /// Weather station code.
    pub weather_code: Option<String>,
    /// Internet service provider name.
    pub isp: Option<String>,
    /// Autonomous system number (for example `"3320"`).
    pub autonomous_system_number: Option<String>,
    /// Autonomous system organization name.
    pub autonomous_system_organization: Option<String>,
    /// Connection type (for example `"Cable/DSL"`).
    pub connection_type: Option<String>,
    /// Connection usage type (for example `"residential"`).
    pub connection_usage_type: Option<String>,
    /// Connection organization name.
    pub connection_organization: Option<String>,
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

type Transport = HyperClient<HttpsConnector<HttpConnector>, Full<Bytes>>;

/// An async IP geolocation HTTP client with an in-process LRU cache.
pub struct Client {
    http: Transport,
    base_url: String,
    token: String,
    timeout: Duration,
    concurrency: usize,
    cache: Option<Mutex<LruCache<String, Record>>>,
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
    /// Creates a client targeting `endpoint` (for example `"http://appwrite-geo/v1"`).
    ///
    /// Lookups request `GET {endpoint}/ips/{ip}`.
    pub fn new(endpoint: impl Into<String>) -> Result<Self> {
        let base_url = endpoint.into().trim_end_matches('/').to_string();
        if base_url.is_empty() || !(base_url.starts_with("http://") || base_url.starts_with("https://")) {
            return Err(Error::InvalidEndpoint(base_url));
        }
        Ok(Self {
            http: build_transport(DEFAULT_IDLE_TIMEOUT)?,
            base_url,
            token: String::new(),
            timeout: DEFAULT_TIMEOUT,
            concurrency: DEFAULT_CONCURRENCY,
            cache: NonZeroUsize::new(DEFAULT_CACHE_SIZE).map(|cap| Mutex::new(LruCache::new(cap))),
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
    pub async fn locate<'a>(&self, ips: impl IntoIterator<Item = &'a str>) -> HashMap<&'a str, Record> {
        let ips: HashSet<&str> = ips.into_iter().filter(|ip| !ip.is_empty()).collect();
        let mut located = HashMap::new();
        let mut missing = Vec::new();
        if let Some(cache) = &self.cache {
            let mut cache = cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            for ip in ips {
                match cache.get(ip) {
                    Some(record) => drop(located.insert(ip, record.clone())),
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
                located.insert(ip, record);
            }
        } else {
            located.extend(found);
        }
        located
    }

    async fn fetch(&self, ip: &str) -> Option<Record> {
        let uri = format!("{}/ips/{ip}", self.base_url);
        let mut builder = hyper::Request::builder().method(hyper::Method::GET).uri(uri);
        if !self.token.is_empty() {
            builder = builder.header(hyper::header::AUTHORIZATION, format!("Bearer {}", self.token));
        }
        let request = builder.body(Full::new(Bytes::new())).ok()?;
        let deadline = tokio::time::Instant::now() + self.timeout;
        let response = tokio::time::timeout_at(deadline, self.http.request(request)).await.ok()?.ok()?;
        if response.status() != hyper::StatusCode::OK {
            let _ = tokio::time::timeout_at(deadline, response.into_body().collect()).await;
            return None;
        }
        let bytes = tokio::time::timeout_at(deadline, response.into_body().collect()).await.ok()?.ok()?.to_bytes();
        let value: Value = serde_json::from_slice(&bytes).ok()?;
        Record::from_json(&value)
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
}
