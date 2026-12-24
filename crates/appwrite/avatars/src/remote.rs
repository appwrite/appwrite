//! What avatars fetch from other servers: the `clientForAvatars` and `publicURL` resources of
//! `app/init/resources.php`, and the browser that takes screenshots.
//!
//! A request names these URLs, so each one is checked before it is requested
//! ([`Remote::check`]), and the client checks the address it connects to, on every redirect.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use bytes::Bytes;
use serde_json::Value;
use utopia_client::{Client, IpRange, Method, PublicInternet};
use utopia_http::StatusCode;
use utopia_smtp::{PublicHostname, RecursiveLookup};
use utopia_validators::object::{Url, Validator};

use appwrite_core::Error;

use crate::url;

/// `APP_STORAGE_READ_BUFFER`: the most a server's answer may hold (`CURLOPT_MAXFILESIZE_LARGE`).
const MAX_BODY: usize = 20 * 1000 * 1000;
const MAX_REDIRECTS: usize = 5;

/// A server's answer.
pub(crate) struct Answer {
    pub status: StatusCode,
    pub body: Vec<u8>,
    location: Option<String>,
}

pub(crate) struct Remote {
    client: Client,
    /// Reaches the browser, which is an internal service.
    browser: Client,
    hostname: PublicHostname,
}

static INSTALLED: OnceLock<Client> = OnceLock::new();

/// Has the process reach other servers through `client` instead (a test's adapter). Only before
/// the first request that needs one.
#[doc(hidden)]
pub fn install_client(client: Client) {
    let _ = INSTALLED.set(client);
}

/// Shared by the process. A malformed setting fails each request that needs it, as PHP's
/// resources throw.
pub(crate) fn remote() -> Result<&'static Remote, Error> {
    static REMOTE: OnceLock<Result<Remote, String>> = OnceLock::new();
    REMOTE.get_or_init(Remote::from_env).as_ref().map_err(|error| Error::internal(error.clone()))
}

fn list(value: &str) -> impl Iterator<Item = &str> {
    value.split(',').map(str::trim).filter(|entry| !entry.is_empty())
}

impl Remote {
    fn from_env() -> Result<Self, String> {
        let allowed = utopia_system::env_or("_APP_ALLOWED_INTERNAL_ADDRESSES", "");
        let allowed = list(&allowed).map(IpRange::parse).collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
        let destinations = PublicInternet::with_allowed(allowed);
        // Never the container's own resolver, which knows internal names.
        let servers = utopia_system::env("_APP_DNS_EXTERNAL")
            .or_else(|| utopia_system::env("_APP_DNS"))
            .unwrap_or_else(|| "8.8.8.8".to_owned());
        let servers: Vec<&str> = list(&servers).collect();
        let lookup = RecursiveLookup::new(&servers).map_err(|e| e.to_string())?;
        let installed = INSTALLED.get();
        let client = installed.cloned().unwrap_or_else(|| {
            Client::new().with_destinations(Arc::new(destinations.clone())).with_trace_propagation(false)
        });
        Ok(Self {
            client: client.with_connect_timeout(Duration::from_secs(5)).with_timeout(Duration::from_secs(15)),
            browser: installed
                .cloned()
                .unwrap_or_default()
                .with_timeout(Duration::from_secs(30))
                .with_follow_redirects(true)
                .with_max_redirects(MAX_REDIRECTS),
            hostname: PublicHostname::new(destinations, lookup),
        })
    }

    /// The rest of [`PublicUrl`](crate::http::avatars::params::PublicUrl)'s check: the host is or
    /// resolves to an address Appwrite may connect to on a user's behalf.
    pub(crate) async fn check(&self, url: &str) -> Result<(), String> {
        self.hostname.address(&host(url)).await.map(|_| ())
    }

    /// GETs `url` without following redirects.
    pub(crate) async fn get(&self, url: &str) -> Result<Answer, utopia_client::Error> {
        get(&self.client, url, &[]).await
    }

    /// `safeFetch()`: GETs `url` and follows its redirects one at a time, checking each URL as the
    /// first one was. Returns the answer and the URL that gave it.
    pub(crate) async fn follow(&self, url: &str, user_agent: &str) -> Result<(Answer, String), String> {
        let mut url = url.to_owned();
        for _ in 0..=MAX_REDIRECTS {
            is_public(&url)?;
            self.check(&url).await?;
            let answer = get(&self.client, &url, &[("User-Agent", user_agent)]).await.map_err(|e| e.to_string())?;
            match &answer.location {
                Some(location) if answer.status.is_redirection() => url = url::resolve(&url, location),
                _ => return Ok((answer, url)),
            }
        }
        Err("Too many redirects.".to_owned())
    }

    /// A photo at `url`: `None` for anything but a 200 with a body. The sources of a photo are
    /// tried one after another, so none may hold the request for long.
    pub(crate) async fn photo(&self, url: &str) -> Option<Vec<u8>> {
        let client = self
            .client
            .with_follow_redirects(true)
            .with_max_redirects(MAX_REDIRECTS)
            .with_connect_timeout(Duration::from_secs(2))
            .with_timeout(Duration::from_secs(5));
        let answer = get(&client, url, &[]).await.ok()?;
        (answer.status == StatusCode::OK && !answer.body.is_empty()).then_some(answer.body)
    }

    /// The browser's screenshot for `config`.
    pub(crate) async fn screenshot(&self, config: &Value) -> Result<Bytes, String> {
        let endpoint = utopia_system::env_or("_APP_BROWSER_HOST", "http://appwrite-browser:3000/v1");
        let request = self
            .browser
            .post(format!("{endpoint}/screenshots"))
            .header("Content-Type", "application/json")
            .body(config.to_string());
        let answer = request.send().await.map_err(|e| e.to_string())?;
        if answer.status().as_u16() >= 400 {
            return Err(format!("Screenshot service failed: {}", String::from_utf8_lossy(answer.body())));
        }
        let screenshot = answer.into_body();
        if screenshot.is_empty() || screenshot.as_ref() == b"0" {
            return Err("Screenshot not generated".to_owned());
        }
        Ok(screenshot)
    }
}

async fn get(client: &Client, url: &str, headers: &[(&str, &str)]) -> Result<Answer, utopia_client::Error> {
    let mut request = client.request(Method::GET, url);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let mut body = Vec::new();
    let answer = request
        .stream(|chunk| {
            if body.len() + chunk.len() > MAX_BODY {
                return Err("Maximum file size exceeded".into());
            }
            body.extend_from_slice(&chunk);
            Ok(())
        })
        .await?;
    let location = answer.headers().get_all("location").iter().next_back();
    let location = location.map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned());
    Ok(Answer { status: answer.status(), body, location: location.filter(|value| !value.is_empty()) })
}

fn host(url: &str) -> String {
    let host = php_std::url::parse_url(url.as_bytes()).and_then(|url| url.host().map(|host| host.into_owned()));
    String::from_utf8_lossy(&host.unwrap_or_default()).into_owned()
}

/// `Appwrite\Network\Validator\PublicURL` without its DNS lookup, which [`Remote::check`] makes:
/// an http(s) URL whose host is a known public domain or an IP address.
pub(crate) fn is_public(url: &str) -> Result<(), String> {
    let validator = Url { allowed_schemes: vec!["http".to_owned(), "https".to_owned()], ..Url::default() };
    validator.check(&Value::from(url))?;
    let host = host(url);
    if host.trim_matches(['[', ']']).parse::<std::net::IpAddr>().is_ok() {
        return Ok(());
    }
    if utopia_domains::Domain::new(&host).is_ok_and(|domain| domain.is_known()) {
        return Ok(());
    }
    Err(format!("Hostname '{host}' is not a known public domain."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_urls_are_fetched() {
        for url in [
            "https://appwrite.io/a?b=c",
            "http://example.co.uk:8080",
            "http://93.184.216.34/",
            "http://[2606:4700::1]/",
        ] {
            assert_eq!(is_public(url), Ok(()), "{url}");
        }
        for url in
            ["http://localhost/", "http://appwrite/v1", "http://db.internal", "http://metadata.svc.cluster.local"]
        {
            let host = host(url);
            assert_eq!(is_public(url), Err(format!("Hostname '{host}' is not a known public domain.")), "{url}");
        }
        for url in ["", "example.com", "ftp://example.com/a", "file:///etc/passwd", "javascript:alert(1)"] {
            assert!(is_public(url).is_err_and(|reason| reason.contains("URL")), "{url}");
        }
    }

    /// The addresses an allowed URL may still name.
    #[utopia_async::test]
    async fn internal_addresses_are_refused() {
        let remote = Remote::from_env().unwrap();
        for url in [
            "http://127.0.0.1/",
            "http://10.0.0.1",
            "http://169.254.169.254/latest",
            "http://[::1]/",
            "http://[::ffff:10.0.0.1]/",
        ] {
            assert!(remote.check(url).await.is_err_and(|reason| reason.contains("private or reserved")), "{url}");
        }
        assert_eq!(remote.check("http://93.184.216.34/").await, Ok(()));
    }
}
