//! Geo lookups through the `appwrite-geo` service (`Appwrite\Geo\Geo`), over
//! [`utopia_geo::Client`].

use std::net::IpAddr;
use std::time::Duration;

/// How long a lookup may take before the IP is unknown.
const TIMEOUT: Duration = Duration::from_secs(3);

/// The country an IP is in, `--` without an endpoint and secret.
pub struct Geo {
    client: Option<utopia_geo::Client>,
}

impl Geo {
    pub fn new(endpoint: Option<String>, secret: Option<String>) -> Self {
        let client = match (endpoint, secret) {
            (Some(endpoint), Some(secret)) => {
                utopia_geo::Client::new(endpoint).ok().map(|client| client.with_token(secret).with_timeout(TIMEOUT))
            }
            _ => None,
        };
        Self { client }
    }

    /// The same lookups, given up after `timeout` (3s by default).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.client = self.client.map(|client| client.with_timeout(timeout));
        self
    }

    /// Upper-case ISO country code, or `--` when unknown. An invalid IP is
    /// looked up as `0.0.0.0`, as `Geo::get()` does.
    pub async fn country_code(&self, ip: &str) -> String {
        let Some(client) = &self.client else {
            return "--".to_owned();
        };
        let ip = if ip.parse::<IpAddr>().is_ok() { ip } else { "0.0.0.0" };
        match client.lookup(ip).await.and_then(|record| record.country_code) {
            Some(code) => code.to_ascii_uppercase(),
            None => "--".to_owned(),
        }
    }
}
