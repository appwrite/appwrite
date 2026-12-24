//! Browser screenshot HTTP client (`Appwrite\Screenshots\Client`), ephemeral HS256 JWT
//! signing via `utopia-auth::jwt::Hs256`, Cloud Zero preview token signing (`Zero\Preview`),
//! and framework-specific capture sleep timing (`app/config/frameworks.php`).

use std::collections::BTreeMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use utopia_auth::jwt::Hs256;
use utopia_client::{Client, Request};

/// `Appwrite\Auth\Key::PURPOSE_CLAIM` and `Key::PURPOSE`.
const KEY_PURPOSE_CLAIM: &str = "purpose";
const KEY_PURPOSE: &str = "key";

/// `API_KEY_EPHEMERAL` (`app/init/constants.php`).
const API_KEY_EPHEMERAL: &str = "ephemeral";

/// Ephemeral screenshot JWT TTL in seconds (`new JWT(..., 'HS256', 900, 0)`).
const EPHEMERAL_JWT_MAX_AGE_SECS: i64 = 900;

/// Browser-side screenshot timeout in milliseconds (`Client::create`).
const BROWSER_CAPTURE_TIMEOUT_MS: u64 = 60_000;

/// Browser viewport dimensions (`Client::create`).
const VIEWPORT_WIDTH: u32 = 1280;
const VIEWPORT_HEIGHT: u32 = 720;
const DEVICE_SCALE_FACTOR: f64 = 1.5;

/// `Appwrite\Cloud\Zero\Preview::HEADER` and `Preview::PURPOSE`.
pub const ZERO_TOKEN_HEADER: &str = "x-appwrite-zero-token";
const ZERO_TOKEN_PURPOSE: &str = "zero-access";

/// Metrics disabled during internal screenshot capture (`Screenshots::getHeaders`).
const DISABLED_METRICS: &[&str] = &[
    "executions",
    "executions.compute",
    "executions.mbSeconds",
    "network.requests",
    "network.inbound",
    "network.outbound",
    "sites.executions",
    "sites.executions.compute",
    "sites.executions.mbSeconds",
];

/// Error returned by the browser screenshot client (`Appwrite\Screenshots\Exception`).
#[derive(Debug, Clone)]
pub struct BrowserError {
    pub message: String,
    pub code: u16,
}

impl BrowserError {
    pub fn new(message: impl Into<String>, code: u16) -> Self {
        Self { message: message.into(), code }
    }

    /// True when the browser service rejected the host as non-publicly-routable
    /// (`str_contains($th->getMessage(), 'is not publicly routable')`).
    pub fn is_unroutable(&self) -> bool {
        self.message.contains("is not publicly routable")
    }
}

impl std::fmt::Display for BrowserError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for BrowserError {}

/// Abstract browser client so `ScreenshotRunner` can be unit-tested with deterministic PNGs/errors.
#[async_trait]
pub trait BrowserClient: Send + Sync {
    async fn capture(
        &self,
        url: &str,
        theme: &str,
        headers: &BTreeMap<String, String>,
        sleep_ms: u64,
    ) -> Result<Vec<u8>, BrowserError>;

    /// Captures both light and dark themes. Implementations talking to `appwrite-browser` >= 0.4
    /// load the page once via `themes: ["light", "dark"]`; the default falls back to two captures.
    async fn capture_pair(
        &self,
        url: &str,
        headers: &BTreeMap<String, String>,
        sleep_ms: u64,
    ) -> Result<(Vec<u8>, Vec<u8>), BrowserError> {
        let (light_res, dark_res) =
            tokio::join!(self.capture(url, "light", headers, sleep_ms), self.capture(url, "dark", headers, sleep_ms));
        match (light_res, dark_res) {
            (Ok(light), Ok(dark)) => Ok((light, dark)),
            (Err(e), _) | (_, Err(e)) => Err(e),
        }
    }
}

/// Production HTTP client talking to `_APP_BROWSER_HOST/screenshots`.
#[derive(Clone)]
pub struct HttpBrowserClient {
    base_url: String,
    client: Client,
}

impl HttpBrowserClient {
    pub fn new(base_url: impl Into<String>, timeout: Duration) -> Self {
        let client = Client::new().with_timeout(timeout);
        Self { base_url: base_url.into().trim_end_matches('/').to_owned(), client }
    }

    async fn post_screenshot(&self, payload: &Value) -> Result<(u16, String, bytes::Bytes), BrowserError> {
        let endpoint = format!("{}/screenshots", self.base_url);
        let body = serde_json::to_vec(payload).map_err(|e| BrowserError::new(e.to_string(), 0))?;

        let request = Request::post(&endpoint)
            .header("content-type", "application/json")
            .body(bytes::Bytes::from(body))
            .map_err(|e| BrowserError::new(e.to_string(), 0))?;

        let response = self.client.send(request).await.map_err(|e| BrowserError::new(e.to_string(), 0))?;
        let status = response.status().as_u16();
        let content_type =
            response.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_owned();
        Ok((status, content_type, response.into_body()))
    }
}

fn parse_error_message(status: u16, bytes: &[u8]) -> String {
    serde_json::from_slice::<Value>(bytes)
        .ok()
        .and_then(|v| v.get("error").and_then(Value::as_str).map(str::to_owned))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("Screenshot failed with status {status}"))
}

fn decode_theme_screenshot(body: &Value, theme: &str, status: u16) -> Result<Vec<u8>, BrowserError> {
    let encoded = body
        .get("screenshots")
        .and_then(|s| s.get(theme))
        .and_then(Value::as_str)
        .ok_or_else(|| BrowserError::new(format!("Screenshot failed: missing '{theme}' image"), status))?;
    php_std::encoding::base64_decode(encoded.as_bytes(), true)
        .ok_or_else(|| BrowserError::new(format!("Screenshot failed: invalid '{theme}' base64"), status))
}

#[async_trait]
impl BrowserClient for HttpBrowserClient {
    async fn capture(
        &self,
        url: &str,
        theme: &str,
        headers: &BTreeMap<String, String>,
        sleep_ms: u64,
    ) -> Result<Vec<u8>, BrowserError> {
        let payload = json!({
            "url": url,
            "theme": theme,
            "headers": headers,
            "sleep": sleep_ms,
            "timeout": BROWSER_CAPTURE_TIMEOUT_MS,
            "viewport": {
                "width": VIEWPORT_WIDTH,
                "height": VIEWPORT_HEIGHT,
            },
            "deviceScaleFactor": DEVICE_SCALE_FACTOR,
        });

        let (status, content_type, bytes) = self.post_screenshot(&payload).await?;

        if status >= 400 {
            return Err(BrowserError::new(parse_error_message(status, &bytes), status));
        }

        if !content_type.to_ascii_lowercase().starts_with("image/") {
            return Err(BrowserError::new("Screenshot failed: invalid content type", status));
        }

        Ok(bytes.to_vec())
    }

    async fn capture_pair(
        &self,
        url: &str,
        headers: &BTreeMap<String, String>,
        sleep_ms: u64,
    ) -> Result<(Vec<u8>, Vec<u8>), BrowserError> {
        let payload = json!({
            "url": url,
            "themes": ["light", "dark"],
            "headers": headers,
            "sleep": sleep_ms,
            "timeout": BROWSER_CAPTURE_TIMEOUT_MS,
            "viewport": {
                "width": VIEWPORT_WIDTH,
                "height": VIEWPORT_HEIGHT,
            },
            "deviceScaleFactor": DEVICE_SCALE_FACTOR,
        });

        let (status, content_type, bytes) = self.post_screenshot(&payload).await?;

        if status >= 400 {
            let err = BrowserError::new(parse_error_message(status, &bytes), status);
            // Fall back to two separate requests if a strict older server rejects `themes`,
            // while propagating unroutable-host errors (even if the hostname contains "themes").
            if status == 400 && !err.is_unroutable() && err.message.contains("themes") {
                let (light_res, dark_res) = tokio::join!(
                    self.capture(url, "light", headers, sleep_ms),
                    self.capture(url, "dark", headers, sleep_ms),
                );
                return match (light_res, dark_res) {
                    (Ok(light), Ok(dark)) => Ok((light, dark)),
                    (Err(e), _) | (_, Err(e)) => Err(e),
                };
            }
            return Err(err);
        }

        let ct = content_type.to_ascii_lowercase();
        if ct.starts_with("application/json") {
            let parsed: Value = serde_json::from_slice(&bytes)
                .map_err(|_| BrowserError::new("Screenshot failed: invalid JSON response", status))?;
            let light = decode_theme_screenshot(&parsed, "light", status)?;
            let dark = decode_theme_screenshot(&parsed, "dark", status)?;
            return Ok((light, dark));
        }

        // Older appwrite-browser releases strip unknown `themes` and return the default `light` image.
        if ct.starts_with("image/") {
            let dark = self.capture(url, "dark", headers, sleep_ms).await?;
            return Ok((bytes.to_vec(), dark));
        }

        Err(BrowserError::new("Screenshot failed: invalid content type", status))
    }
}

/// Framework-specific sleep duration in milliseconds (`app/config/frameworks.php`).
pub fn framework_screenshot_sleep(framework: &str) -> u64 {
    match framework {
        "vue" | "lynx" | "flutter" => 5000,
        _ => 3000,
    }
}

/// Builds the capture request headers (`x-appwrite-project`, `x-appwrite-hostname`,
/// `x-appwrite-key`, and optionally `x-appwrite-zero-token` on Cloud Zero).
pub fn build_capture_headers(
    signing_key: &str,
    project_id: &str,
    project_sequence: &str,
    rule_domain: &str,
    rule_deployment_id: &str,
    zero_secret: Option<&str>,
) -> Result<BTreeMap<String, String>, String> {
    let now_unix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
    let ephemeral_key =
        build_ephemeral_key(signing_key, project_id, project_sequence, rule_domain, rule_deployment_id, now_unix)?;

    let mut headers = BTreeMap::new();
    headers.insert("x-appwrite-project".to_owned(), project_id.to_owned());
    headers.insert("x-appwrite-hostname".to_owned(), rule_domain.to_owned());
    headers.insert("x-appwrite-key".to_owned(), ephemeral_key);

    if let Some(secret) = zero_secret.filter(|s| !s.is_empty()) {
        headers.insert(ZERO_TOKEN_HEADER.to_owned(), zero_access_token(secret));
    }

    Ok(headers)
}

/// Encodes `ephemeral_<HS256 JWT>` using `utopia_auth::jwt::Hs256`, matching `Screenshots::getHeaders`.
pub fn build_ephemeral_key(
    signing_key: &str,
    project_id: &str,
    project_sequence: &str,
    hostname: &str,
    deployment_id: &str,
    now_unix: i64,
) -> Result<String, String> {
    let signer = Hs256::new(signing_key.as_bytes()).map_err(|e| e.to_string())?;
    let claims = json!({
        KEY_PURPOSE_CLAIM: KEY_PURPOSE,
        "projectId": project_id,
        "projectSequence": project_sequence,
        "hostname": hostname,
        "deploymentId": deployment_id,
        "hostnameOverride": true,
        "disabledMetrics": DISABLED_METRICS,
        "bannerDisabled": true,
        "previewAuthDisabled": true,
        "deploymentStatusIgnored": true,
        "runtimeEphemeral": true,
        "exp": now_unix + EPHEMERAL_JWT_MAX_AGE_SECS,
    });
    let token = signer.sign(&claims).map_err(|e| format!("sign ephemeral JWT: {e}"))?;
    Ok(format!("{API_KEY_EPHEMERAL}_{token}"))
}

/// `Appwrite\Cloud\Zero\Preview::token($secret)` = `hash_hmac('sha256', 'zero-access', $secret)`.
pub fn zero_access_token(secret: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key size");
    mac.update(ZERO_TOKEN_PURPOSE.as_bytes());
    php_std::encoding::bin2hex(&mac.finalize().into_bytes())
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    #[test]
    fn encodes_valid_hs256_ephemeral_jwt_and_zero_token() {
        let now = 1_700_000_000i64;
        let token = build_ephemeral_key("secret-key", "proj1", "42", "site.appwrite.network", "dep1", now).unwrap();
        let jwt = token.strip_prefix("ephemeral_").unwrap();

        let verifier = Hs256::new(b"secret-key").unwrap();
        let claims: Value = verifier.verify(jwt, now, 0).unwrap();
        assert_eq!(claims["purpose"], "key");
        assert_eq!(claims["projectId"], "proj1");
        assert_eq!(claims["projectSequence"], "42");
        assert_eq!(claims["hostname"], "site.appwrite.network");
        assert_eq!(claims["deploymentId"], "dep1");
        assert_eq!(claims["hostnameOverride"], true);
        assert_eq!(claims["bannerDisabled"], true);
        assert_eq!(claims["previewAuthDisabled"], true);
        assert_eq!(claims["deploymentStatusIgnored"], true);
        assert_eq!(claims["runtimeEphemeral"], true);
        assert_eq!(claims["exp"], 1_700_000_900);
        assert_eq!(claims["disabledMetrics"].as_array().unwrap().len(), 9);

        // Verify Zero HMAC matches PHP `hash_hmac('sha256', 'zero-access', 'my-secret')`
        let zero = zero_access_token("my-secret");
        assert_eq!(zero.len(), 64);
        assert_eq!(zero, "4484dddd7dbd843ee6be5e2d99a6f8c0744a58cc6c538ee98bb59a1b03a4838a");
    }

    #[test]
    fn framework_sleep_matches_frameworks_php() {
        assert_eq!(framework_screenshot_sleep("vue"), 5000);
        assert_eq!(framework_screenshot_sleep("lynx"), 5000);
        assert_eq!(framework_screenshot_sleep("flutter"), 5000);
        assert_eq!(framework_screenshot_sleep("nextjs"), 3000);
        assert_eq!(framework_screenshot_sleep(""), 3000);
    }

    #[tokio::test]
    async fn http_browser_client_parses_png_errors_and_invalid_content_type() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            for mode in ["ok", "unroutable", "bad_ct"] {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 4096];
                let n = stream.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                assert!(req.starts_with("POST /v1/screenshots HTTP/1.1"), "req={req}");

                let resp = match mode {
                    "ok" => b"HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: 4\r\n\r\n\x89PNG".to_vec(),
                    "unroutable" => {
                        let body = r#"{"error":"Host 127.0.0.1 is not publicly routable"}"#;
                        format!(
                            "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                            body.len()
                        )
                        .into_bytes()
                    }
                    _ => b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 2\r\n\r\nok".to_vec(),
                };
                stream.write_all(&resp).await.unwrap();
            }
        });

        let client = HttpBrowserClient::new(format!("http://{addr}/v1"), Duration::from_secs(5));
        let headers = BTreeMap::from([("x-appwrite-project".to_owned(), "p1".to_owned())]);

        let png = client.capture("https://example.com/", "light", &headers, 3000).await.unwrap();
        assert_eq!(png, b"\x89PNG");

        let err = client.capture("https://example.com/", "dark", &headers, 3000).await.unwrap_err();
        assert_eq!(err.code, 400);
        assert!(err.is_unroutable(), "err={err}");

        let bad = client.capture("https://example.com/", "light", &headers, 3000).await.unwrap_err();
        assert_eq!(bad.message, "Screenshot failed: invalid content type");

        server.await.unwrap();
    }

    #[tokio::test]
    async fn capture_pair_decodes_dual_theme_json_in_single_request_and_falls_back_on_legacy_image() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let light_b64 = php_std::encoding::base64_encode(b"\x89PNG-light");
        let dark_b64 = php_std::encoding::base64_encode(b"\x89PNG-dark");

        let server = tokio::spawn(async move {
            // 1. Dual-theme JSON response (appwrite-browser >= 0.4)
            {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 4096];
                let n = stream.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                assert!(req.contains(r#""themes":["light","dark"]"#), "req={req}");

                let body = json!({
                    "format": "png",
                    "screenshots": { "light": light_b64, "dark": dark_b64 }
                })
                .to_string();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(resp.as_bytes()).await.unwrap();
            }

            // 2. Legacy appwrite-browser: strips `themes` and returns `image/png` (light), then worker fetches `dark`.
            {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 4096];
                let _ = stream.read(&mut buf).await.unwrap();
                stream
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nConnection: close\r\nContent-Length: 10\r\n\r\nlegacy-lgt",
                    )
                    .await
                    .unwrap();

                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 4096];
                let n = stream.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                assert!(req.contains(r#""theme":"dark""#), "req={req}");
                stream
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nConnection: close\r\nContent-Length: 10\r\n\r\nlegacy-drk",
                    )
                    .await
                    .unwrap();
            }

            // 3. Unroutable 400 propagates directly without fallback (even if hostname contains "themes")
            {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 4096];
                let _ = stream.read(&mut buf).await.unwrap();
                let body = r#"{"error":"Host 'themes.internal' is not publicly routable."}"#;
                let resp = format!(
                    "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(resp.as_bytes()).await.unwrap();
            }

            // 4. Strict 400 rejecting unknown `themes` falls back to two single-theme requests
            {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 4096];
                let _ = stream.read(&mut buf).await.unwrap();
                let body = r#"{"error":"Unknown field: themes"}"#;
                let resp = format!(
                    "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(resp.as_bytes()).await.unwrap();

                for _ in 0..2 {
                    let (mut stream, _) = listener.accept().await.unwrap();
                    let mut buf = vec![0u8; 4096];
                    let n = stream.read(&mut buf).await.unwrap();
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let payload = if req.contains(r#""theme":"dark""#) { b"strict-drk" } else { b"strict-lgt" };
                    let mut resp = b"HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nConnection: close\r\nContent-Length: 10\r\n\r\n".to_vec();
                    resp.extend_from_slice(payload);
                    stream.write_all(&resp).await.unwrap();
                }
            }
        });

        let client = HttpBrowserClient::new(format!("http://{addr}/v1"), Duration::from_secs(5));
        let headers = BTreeMap::from([("x-appwrite-project".to_owned(), "p1".to_owned())]);

        let (light, dark) = client.capture_pair("https://example.com/", &headers, 3000).await.unwrap();
        assert_eq!(light, b"\x89PNG-light");
        assert_eq!(dark, b"\x89PNG-dark");

        let (legacy_light, legacy_dark) = client.capture_pair("https://example.com/", &headers, 3000).await.unwrap();
        assert_eq!(legacy_light, b"legacy-lgt");
        assert_eq!(legacy_dark, b"legacy-drk");

        let err = client.capture_pair("http://themes.internal/", &headers, 3000).await.unwrap_err();
        assert_eq!(err.code, 400);
        assert!(err.is_unroutable());

        let (strict_light, strict_dark) = client.capture_pair("https://example.com/", &headers, 3000).await.unwrap();
        assert_eq!(strict_light, b"strict-lgt");
        assert_eq!(strict_dark, b"strict-drk");

        server.await.unwrap();
    }
}
