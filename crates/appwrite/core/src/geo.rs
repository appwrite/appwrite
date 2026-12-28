//! Where an IP is (`Appwrite\Geo\Geo`): its country and continent from the database embedded
//! in [`utopia_geo`], or what a geo service answers, for an edition with a larger database.

use std::net::IpAddr;
use std::time::Duration;

pub use utopia_geo::Record;

/// How long a service lookup may take before the IP is unknown.
const TIMEOUT: Duration = Duration::from_secs(3);

enum Source {
    /// The database embedded in [`utopia_geo`].
    Embedded,
    /// A geo service, or `None` without a usable endpoint and a secret: nothing is looked up.
    Service(Option<Box<utopia_geo::Client>>),
}

/// Where an IP is.
pub struct Geo {
    source: Source,
}

impl Geo {
    /// Lookups in the embedded database: countries and continents.
    pub fn embedded() -> Self {
        Self { source: Source::Embedded }
    }

    /// Lookups against the geo service at `endpoint` (`Appwrite\Geo\Client::pooled()`), which
    /// answers whatever its database holds. Without a secret, every IP is unknown.
    pub fn service(endpoint: impl Into<String>, secret: Option<String>) -> Self {
        let client = match secret {
            Some(secret) => utopia_geo::Client::new(endpoint)
                .inspect_err(|_| tracing::warn!("the geo service's endpoint is invalid: every IP is unknown"))
                .ok()
                .map(|client| Box::new(client.with_token(secret).with_timeout(TIMEOUT))),
            None => {
                tracing::warn!("the geo service has no secret: every IP is unknown");
                None
            }
        };
        Self { source: Source::Service(client) }
    }

    /// The same lookups, a service's given up after `timeout` (3s by default).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        if let Source::Service(client) = self.source {
            self.source = Source::Service(client.map(|client| Box::new(client.with_timeout(timeout))));
        }
        self
    }

    /// The record of `ip`: `None` for an IP no country is known for, and when a service's
    /// lookup fails (`Appwrite\Geo\Client::lookup()` returns `null`). An invalid IP is looked
    /// up as `0.0.0.0`, as `Geo::get()` does.
    pub async fn record(&self, ip: &str) -> Option<Record> {
        let client = match &self.source {
            Source::Embedded => return Record::lookup(ip.parse().ok()?),
            Source::Service(client) => client.as_ref()?,
        };
        let ip = if ip.parse::<IpAddr>().is_ok() { ip } else { "0.0.0.0" };
        client.lookup(ip).await
    }

    /// Upper-case ISO country code, or `--` when unknown.
    pub async fn country_code(&self, ip: &str) -> String {
        match self.record(ip).await.and_then(|record| record.country_code) {
            Some(code) => code.to_ascii_uppercase(),
            None => "--".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    use super::*;

    /// A geo service on a free port that answers `/v1/ips/203.0.113.10` with a record, any
    /// other IP with a `500`, and keeps the paths it was asked for.
    fn service() -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let paths = Arc::new(Mutex::new(Vec::new()));
        let seen = paths.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut buffer = [0; 4096];
                let read = stream.read(&mut buffer).unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..read]).into_owned();
                let path = request.split(' ').nth(1).unwrap_or_default().to_owned();
                let (status, body) = if path == "/v1/ips/203.0.113.10" {
                    ("200 OK", r#"{"countryCode":"DE","continentCode":"EU","city":{"en":"Berlin"},"isp":"Example"}"#)
                } else {
                    ("500 Internal Server Error", "")
                };
                seen.lock().unwrap().push(path);
                let response =
                    format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = stream.write_all(response.as_bytes());
            }
        });
        (format!("http://127.0.0.1:{port}/v1"), paths)
    }

    #[utopia_async::test]
    async fn a_record_carries_every_field_the_service_answers() {
        let (endpoint, _) = service();
        let geo = Geo::service(endpoint, Some("secret".to_owned()));

        let record = geo.record("203.0.113.10").await.unwrap();

        assert_eq!(record.country_code.as_deref(), Some("de"));
        assert_eq!(record.continent_code.as_deref(), Some("EU"));
        assert_eq!(record.city.as_deref(), Some("Berlin"));
        assert_eq!(record.isp.as_deref(), Some("Example"));
        assert_eq!(geo.country_code("203.0.113.10").await, "DE");
    }

    #[utopia_async::test]
    async fn a_failed_lookup_has_no_record() {
        let (endpoint, paths) = service();
        let geo = Geo::service(endpoint, Some("secret".to_owned()));

        assert_eq!(geo.record("198.51.100.1").await, None);
        assert_eq!(geo.country_code("198.51.100.1").await, "--");
        assert_eq!(geo.record("not an ip").await, None);
        assert!(paths.lock().unwrap().contains(&"/v1/ips/0.0.0.0".to_owned()));
    }

    #[utopia_async::test]
    async fn without_a_secret_nothing_is_looked_up() {
        let (endpoint, paths) = service();
        let geo = Geo::service(endpoint, None);

        assert_eq!(geo.record("203.0.113.10").await, None);
        assert_eq!(geo.country_code("203.0.113.10").await, "--");
        assert!(paths.lock().unwrap().is_empty());
    }

    #[utopia_async::test]
    async fn the_embedded_database_answers_countries_and_continents() {
        let geo = Geo::embedded();

        let record = geo.record("8.8.8.8").await.unwrap();

        assert_eq!(record.country_code.as_deref(), Some("us"));
        assert_eq!(record.continent_code.as_deref(), Some("NA"));
        assert_eq!(record.city, None);
        assert_eq!(geo.country_code("8.8.8.8").await, "US");
        assert_eq!(geo.country_code("10.0.0.1").await, "--");
        assert_eq!(geo.record("not an ip").await, None);
    }
}
