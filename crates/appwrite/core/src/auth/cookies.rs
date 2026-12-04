//! The session cookies a response writes: the `domainVerification` and
//! `cookieDomain` resources (`app/init/resources/request.php`) and the
//! deletion of the request's session cookies.

use std::time::{SystemTime, UNIX_EPOCH};

use php_std::filter::{FILTER_VALIDATE_IP, Options, Value, filter_var};
use utopia_domains::Domain;
use utopia_http::{Cookie, Response, same_site};

use crate::platform::Context;

/// `getRegisterable()` of `host`: empty when its suffix is unknown or it is no domain.
fn registerable(host: &str) -> String {
    Domain::new(host).map(|domain| domain.registerable()).unwrap_or_default()
}

/// `filter_var($hostname, FILTER_VALIDATE_IP) !== false`.
fn is_ip(hostname: &str) -> bool {
    let value = Value::Str(hostname.as_bytes().to_vec());
    filter_var(&value, FILTER_VALIDATE_IP, &Options::Flags(0))
        .is_ok_and(|filtered| !matches!(filtered.value, Value::Bool(false)))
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
        if hostname == "localhost" || migration == Some(hostname.as_str()) || is_ip(&hostname) {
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

    /// `X-Fallback-Cookies: []`, for a client whose origin is not verified:
    /// the session it keeps outside cookies is gone.
    pub fn clear_fallback_cookies(&self, response: &mut Response) {
        if !self.domain_verification() {
            response.add("x-fallback-cookies", "[]");
        }
    }
}
