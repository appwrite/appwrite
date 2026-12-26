//! What avatars fetch from other servers, and the browser that takes screenshots.
//!
//! A request names these URLs, so each one is checked before it is requested
//! ([`Remote::check`]), and the client checks the address it connects to, on every redirect.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use bytes::Bytes;
use serde::Serialize;
use serde_json::{Map, Value};
use utopia_client::{Client, HyperAdapter, RequestBuilder, Response, StatusCode, Uri, redirect};
use utopia_dns::lookup::{PublicHostname, Recursive};
use utopia_validators::object::Validator;

use appwrite_core::network::{public_internet, user_agent};
use appwrite_core::validators::PublicUrl;
use appwrite_core::{Error, ErrorType, Result};

/// `APP_STORAGE_READ_BUFFER`: the most a server's answer may hold (`CURLOPT_MAXFILESIZE_LARGE`).
const MAX_BODY: usize = 20 * 1000 * 1000;
const MAX_REDIRECTS: usize = 5;

pub(crate) struct Remote {
    client: Client,
    /// The sources of a photo are few and asked again and again, so their connections are kept
    /// over HTTP/2. A request waits for them, so none may hold it for long.
    photos: Client,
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
pub(crate) fn remote() -> Result<&'static Remote> {
    static REMOTE: OnceLock<std::result::Result<Remote, String>> = OnceLock::new();
    REMOTE.get_or_init(Remote::from_env).as_ref().map_err(|error| Error::internal(error.clone()))
}

impl Remote {
    fn from_env() -> std::result::Result<Self, String> {
        let destinations = public_internet().map_err(|e| e.to_string())?;
        // Never the container's own resolver, which knows internal names.
        let servers = utopia_system::env("_APP_DNS_EXTERNAL")
            .or_else(|| utopia_system::env("_APP_DNS"))
            .unwrap_or_else(|| "8.8.8.8".to_owned());
        let servers: Vec<&str> = servers.split(',').map(str::trim).filter(|server| !server.is_empty()).collect();
        let lookup = Recursive::new(&servers).map_err(|e| e.to_string())?;
        let installed = INSTALLED.get();
        let client = installed.cloned().unwrap_or_else(|| {
            Client::new().with_destinations(Arc::new(destinations.clone())).with_trace_propagation(false)
        });
        let photos = installed.cloned().unwrap_or_else(|| {
            Client::with_adapter(HyperAdapter::negotiated())
                .with_destinations(Arc::new(destinations.clone()))
                .with_trace_propagation(false)
        });
        Ok(Self {
            photos: photos
                .with_max_redirects(MAX_REDIRECTS)
                .with_connect_timeout(Duration::from_secs(2))
                .with_timeout(Duration::from_secs(5)),
            client: client.with_connect_timeout(Duration::from_secs(5)).with_timeout(Duration::from_secs(15)),
            browser: installed.cloned().unwrap_or_default().with_timeout(Duration::from_secs(30)),
            hostname: PublicHostname::new(destinations, lookup),
        })
    }

    /// The rest of [`PublicUrl`]'s check of the `url` parameter: its host is or resolves to an
    /// address Appwrite may connect to on a user's behalf.
    pub(crate) async fn check(&self, url: &str) -> Result<()> {
        let uri: Uri = url.parse().map_err(|_| Error::invalid_param("url", &PublicUrl.description()))?;
        let address = self.hostname.address(uri.host().unwrap_or_default()).await;
        address.map(|_| ()).map_err(|reason| Error::invalid_param("url", &reason))
    }

    /// GETs `url` without following redirects.
    pub(crate) async fn get(&self, url: &str) -> Result<Response<Bytes>> {
        fetch(self.client.get(url)).await.map_err(|_| Error::new(ErrorType::AvatarRemoteUrlFailed))
    }

    /// GETs `url` and follows its redirects one at a time, checking each URL as the
    /// first one was. Returns the answer and the URL that gave it.
    pub(crate) async fn follow(&self, mut url: Uri) -> Result<(Response<Bytes>, Uri)> {
        let failed = || Error::new(ErrorType::AvatarRemoteUrlFailed);
        for _ in 0..=MAX_REDIRECTS {
            let target = url.to_string();
            if !PublicUrl.is_valid(&target.as_str().into()) || self.check(&target).await.is_err() {
                return Err(failed());
            }
            let request = self.client.get(target).header("User-Agent", user_agent());
            let answer = fetch(request).await.map_err(|_| failed())?;
            let location = answer.headers().get_all("location").iter().next_back();
            match location.filter(|location| answer.status().is_redirection() && !location.is_empty()) {
                Some(location) => {
                    let location = String::from_utf8_lossy(location.as_bytes());
                    url = redirect::resolve(&url, location.trim()).map_err(|_| failed())?;
                }
                None => return Ok((answer, url)),
            }
        }
        Err(failed())
    }

    /// A photo at `url`: `None` for anything but a 200 with a body.
    pub(crate) async fn photo(&self, url: &str) -> Option<Bytes> {
        let answer = fetch(self.photos.get(url)).await.ok()?;
        (answer.status() == StatusCode::OK && !answer.body().is_empty()).then(|| answer.into_body())
    }

    pub(crate) async fn screenshot(&self, screenshot: &Screenshot) -> std::result::Result<Bytes, ScreenshotError> {
        let endpoint = utopia_system::env_or("_APP_BROWSER_HOST", "http://appwrite-browser:3000/v1");
        let request = self
            .browser
            .post(format!("{endpoint}/screenshots"))
            .header("Content-Type", "application/json")
            .body(serde_json::to_vec(screenshot)?);
        let answer = request.send().await?;
        if !answer.status().is_success() {
            return Err(ScreenshotError::Refused(String::from_utf8_lossy(answer.body()).into_owned()));
        }
        let image = answer.into_body();
        if image.is_empty() || image.as_ref() == b"0" { Err(ScreenshotError::Empty) } else { Ok(image) }
    }
}

/// The answer to `request`, refused once it is larger than [`MAX_BODY`].
async fn fetch(request: RequestBuilder<'_>) -> std::result::Result<Response<Bytes>, utopia_client::Error> {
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
    Ok(answer.map(|_| body.into()))
}

/// What the browser is asked for. A field left out keeps the browser's own setting.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Screenshot {
    pub url: String,
    pub theme: String,
    pub headers: Map<String, Value>,
    /// Milliseconds to wait once the page has loaded.
    pub sleep: u32,
    pub wait_until: &'static str,
    pub viewport: Viewport,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_scale_factor: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_page: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub geolocation: Option<Geolocation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_touch: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub permissions: Vec<Value>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Viewport {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Serialize)]
pub(crate) struct Geolocation {
    pub latitude: f64,
    pub longitude: f64,
    pub accuracy: f64,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum ScreenshotError {
    #[error(transparent)]
    Request(#[from] serde_json::Error),
    #[error(transparent)]
    Client(#[from] utopia_client::Error),
    #[error("Screenshot service failed: {0}")]
    Refused(String),
    #[error("Screenshot not generated")]
    Empty,
}

#[cfg(test)]
mod tests {
    use super::*;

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
            assert!(remote.check(url).await.is_err_and(|e| e.message.contains("private or reserved")), "{url}");
        }
        assert!(remote.check("http://93.184.216.34/").await.is_ok());
    }
}
