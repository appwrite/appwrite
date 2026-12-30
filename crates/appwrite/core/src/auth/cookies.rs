//! The session cookies a response writes: the `domainVerification` and
//! `cookieDomain` resources (`app/init/resources/request.php`), the cookies a
//! new session and an account switching device are kept in, and the
//! deletion of the request's session cookies.

use std::time::{SystemTime, UNIX_EPOCH};

use utopia_domains::Domain;
use utopia_http::{Cookie, Response, same_site};

use crate::platform::Context;

/// `getRegisterable()` of `host`: empty when its suffix is unknown or it is no domain.
fn registerable(host: &str) -> String {
    Domain::new(host).map(|domain| domain.registerable()).unwrap_or_default()
}

impl Context {
    /// The `domainVerification` resource: the request's `Origin` (else its
    /// `Referer`) and the host it reached share a registrable domain.
    pub fn domain_verification(&self) -> bool {
        let origin = self.request.origin(&self.request.referer(""));
        let host = php_std::url::parse_url(origin.as_bytes())
            .and_then(|url| url.host().map(|host| String::from_utf8_lossy(&host).into_owned()))
            .unwrap_or_default();
        let end = registerable(&host);
        !end.is_empty() && registerable(&self.request.hostname()) == end
    }

    /// The `cookieDomain` resource: none on `localhost`, the migration host
    /// and IP addresses; the registrable domain for the console when it
    /// keeps a root session; else the request's hostname. Each with a
    /// leading dot.
    pub fn cookie_domain(&self) -> Option<String> {
        let hostname = self.request.hostname();
        let config = &self.state.config;
        let migration = config.migration_host.as_deref().filter(|host| !host.is_empty() && *host != "0");
        if hostname == "localhost" || migration == Some(hostname.as_str()) || crate::network::valid_ip(&hostname) {
            return None;
        }
        if self.project.is_console() && config.console_root_session {
            return Some(format!(".{}", registerable(&hostname)));
        }
        Some(format!(".{hostname}"))
    }

    /// Deletes the session cookies the request's store is kept in
    /// (`$store->getKey()`): the legacy one, then the one with `SameSite`.
    pub fn clear_session_cookies(&self, response: &mut Response) {
        let domain = self.cookie_domain();
        let secure = self.request.protocol() == "https";
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs() as i64);
        for (name, same_site) in
            [(format!("{}_legacy", self.store.key), None), (self.store.key.clone(), Some(same_site::NONE))]
        {
            response.add_cookie(Cookie {
                name,
                value: Some(String::new()),
                expire: Some(now - 3600),
                path: Some("/".to_owned()),
                domain: domain.clone(),
                secure: Some(secure),
                http_only: Some(true),
                same_site: same_site.map(str::to_owned),
            });
        }
    }

    /// Sets the cookie pair `key` is kept in (`addCookie($key . '_legacy', ...)`, then
    /// `addCookie($key, ..., Config::getParam('cookieSamesite'))`): `encoded` until `expire`
    /// (Unix seconds), on the cookie domain, secure over HTTPS.
    pub fn set_cookies(&self, response: &mut Response, key: &str, encoded: &str, expire: i64) {
        let domain = self.cookie_domain();
        let secure = self.request.protocol() == "https";
        for (name, same_site) in [(format!("{key}_legacy"), None), (key.to_owned(), Some(same_site::NONE))] {
            response.add_cookie(Cookie {
                name,
                value: Some(encoded.to_owned()),
                expire: Some(expire),
                path: Some("/".to_owned()),
                domain: domain.clone(),
                secure: Some(secure),
                http_only: Some(true),
                same_site: same_site.map(str::to_owned),
            });
        }
    }

    /// The session a sign-in created, for a client whose origin is not verified:
    /// `X-Fallback-Cookies: {"<key>": "<encoded>"}` (`json_encode`, slashes escaped).
    pub fn fallback_session(&self, response: &mut Response, encoded: &str) {
        self.fallback_cookie(response, &self.store.key, encoded);
    }

    /// `X-Fallback-Cookies` with `key` alone, for a client whose origin is not verified.
    pub fn fallback_cookie(&self, response: &mut Response, key: &str, encoded: &str) {
        if self.domain_verification() {
            return;
        }
        let mut fallback = serde_json::Map::new();
        fallback.insert(key.to_owned(), serde_json::Value::String(encoded.to_owned()));
        response.add("x-fallback-cookies", &json_encode(&serde_json::Value::Object(fallback)));
    }

    /// `AuthDevice::refreshCookie()`: the device cookie `key` with `encoded` until `expire`.
    /// A client on fallback cookies replaces its whole set with the header, so it keeps what
    /// the client sent and what the response already set, with the device's entry on top.
    pub fn refresh_device_cookie(&self, response: &mut Response, key: &str, encoded: &str, expire: i64) {
        if !self.domain_verification() {
            let mut fallback = php_array(self.request.header_line_or("x-fallback-cookies", "").as_bytes());
            for value in response.header("x-fallback-cookies").to_vec() {
                for (name, entry) in php_array(value.as_bytes()) {
                    fallback.insert(name, entry);
                }
            }
            fallback.insert(key.to_owned(), serde_json::Value::String(encoded.to_owned()));
            response.remove_header("x-fallback-cookies");
            response.add("x-fallback-cookies", &json_encode(&serde_json::Value::Object(fallback)));
        }
        self.set_cookies(response, key, encoded, expire);
    }

    /// `X-Fallback-Cookies: []`, for a client whose origin is not verified:
    /// the session it keeps outside cookies is gone.
    pub fn clear_fallback_cookies(&self, response: &mut Response) {
        if !self.domain_verification() {
            response.add("x-fallback-cookies", "[]");
        }
    }
}

/// `json_decode($json, true)` when it is an array, as a map: a list's entries under their
/// indexes. Anything else is no array.
fn php_array(json: &[u8]) -> serde_json::Map<String, serde_json::Value> {
    match serde_json::from_slice::<serde_json::Value>(json) {
        Ok(serde_json::Value::Object(map)) => map,
        Ok(serde_json::Value::Array(items)) => {
            items.into_iter().enumerate().map(|(index, item)| (index.to_string(), item)).collect()
        }
        _ => serde_json::Map::new(),
    }
}

/// `json_encode($value)` with PHP's default flags.
fn json_encode(value: &serde_json::Value) -> String {
    php_std::json::to_string(value, php_std::json::Flags::NONE).unwrap_or_else(|_| "[]".to_owned())
}
