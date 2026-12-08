//! Browser screenshot HTTP client (`Appwrite\Screenshots\Client`), ephemeral HS256 JWT
//! signing (`Screenshots::getHeaders`), Cloud Zero preview token signing (`Zero\Preview`),
//! and framework-specific capture sleep timing (`app/config/frameworks.php`).

use std::collections::BTreeMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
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
        let endpoint = format!("{}/screenshots", self.base_url);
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
        let body = serde_json::to_vec(&payload).map_err(|e| BrowserError::new(e.to_string(), 0))?;

        let request = Request::post(&endpoint)
            .header("content-type", "application/json")
            .body(bytes::Bytes::from(body))
            .map_err(|e| BrowserError::new(e.to_string(), 0))?;

        let response = self.client.send(request).await.map_err(|e| BrowserError::new(e.to_string(), 0))?;
        let status = response.status().as_u16();
        let content_type =
            response.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_owned();
        let bytes = response.into_body();

        if status >= 400 {
            let error_msg = serde_json::from_slice::<Value>(&bytes)
                .ok()
                .and_then(|v| v.get("error").and_then(Value::as_str).map(str::to_owned))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("Screenshot failed with status {status}"));
            return Err(BrowserError::new(error_msg, status));
        }

        if !content_type.to_ascii_lowercase().starts_with("image/") {
            return Err(BrowserError::new("Screenshot failed: invalid content type", status));
        }

        Ok(bytes.to_vec())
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

/// Encodes `ephemeral_<HS256 JWT>` matching `Ahc\Jwt\JWT::encode` in `Screenshots::getHeaders`.
pub fn build_ephemeral_key(
    signing_key: &str,
    project_id: &str,
    project_sequence: &str,
    hostname: &str,
    deployment_id: &str,
    now_unix: i64,
) -> Result<String, String> {
    if signing_key.is_empty() {
        return Err("OpenSSL signing key is empty".to_owned());
    }
    let header_json = r#"{"typ":"JWT","alg":"HS256"}"#;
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
    let claims_json = serde_json::to_string(&claims).map_err(|e| format!("encode JWT claims: {e}"))?;

    let header_b64 = URL_SAFE_NO_PAD.encode(header_json.as_bytes());
    let claims_b64 = URL_SAFE_NO_PAD.encode(claims_json.as_bytes());
    let signing_input = format!("{header_b64}.{claims_b64}");

    let mut mac =
        Hmac::<Sha256>::new_from_slice(signing_key.as_bytes()).map_err(|e| format!("HMAC-SHA256 init failed: {e}"))?;
    mac.update(signing_input.as_bytes());
    let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());

    Ok(format!("{API_KEY_EPHEMERAL}_{signing_input}.{sig_b64}"))
}

/// `Appwrite\Cloud\Zero\Preview::token($secret)` = `hash_hmac('sha256', 'zero-access', $secret)`.
pub fn zero_access_token(secret: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key size");
    mac.update(ZERO_TOKEN_PURPOSE.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    #[test]
    fn encodes_valid_hs256_ephemeral_jwt_and_zero_token() {
        let token =
            build_ephemeral_key("secret-key", "proj1", "42", "site.appwrite.network", "dep1", 1_700_000_000).unwrap();
        let jwt = token.strip_prefix("ephemeral_").unwrap();
        let parts: Vec<&str> = jwt.split('.').collect();
        assert_eq!(parts.len(), 3);

        let header: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).unwrap()).unwrap();
        assert_eq!(header, json!({"typ": "JWT", "alg": "HS256"}));

        let claims: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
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

        // Verify HMAC signature
        let mut mac = Hmac::<Sha256>::new_from_slice(b"secret-key").unwrap();
        mac.update(format!("{}.{}", parts[0], parts[1]).as_bytes());
        assert_eq!(parts[2], URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()));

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
}
