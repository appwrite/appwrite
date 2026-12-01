//! Resend HTTP email provider (`POST /emails`).

use std::fmt;
use std::time::Duration;

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Map, Value, json};
use utopia_client::Client as HttpClient;

use crate::message::Email;
use crate::provider::{DeliveryFailure, Provider, ProviderError, SendOutcome};

/// Maximum total Base64-encoded attachment payload size allowed by Resend (40 MiB).
const MAX_ATTACHMENT_ENCODED_BYTES: usize = 40 * 1024 * 1024;
const DEFAULT_BASE_URL: &str = "https://api.resend.com";
const DEFAULT_USER_AGENT: &str = concat!("Utopia Mail/", env!("CARGO_PKG_VERSION"));
const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Configuration for [`ResendProvider`].
///
/// Redacts `api_key` in [`fmt::Debug`].
#[derive(Clone)]
pub struct ResendConfig {
    /// Resend API key (`re_...`, redacted in `Debug`).
    pub api_key: String,
    /// Resend API base URL (defaults to `https://api.resend.com`).
    pub base_url: String,
    /// HTTP `User-Agent` header value.
    pub user_agent: String,
    /// Overall HTTP request timeout.
    pub timeout: Duration,
    /// TCP/TLS connect timeout.
    pub connect_timeout: Duration,
}

impl fmt::Debug for ResendConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResendConfig")
            .field("api_key", &"<redacted>")
            .field("base_url", &self.base_url)
            .field("user_agent", &self.user_agent)
            .field("timeout", &self.timeout)
            .field("connect_timeout", &self.connect_timeout)
            .finish()
    }
}

impl ResendConfig {
    /// Create a [`ResendConfig`] targeting `https://api.resend.com`.
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            base_url: DEFAULT_BASE_URL.to_owned(),
            user_agent: DEFAULT_USER_AGENT.to_owned(),
            timeout: DEFAULT_REQUEST_TIMEOUT,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
        }
    }

    /// Override the Resend API base URL (e.g. for testing).
    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }
}

/// Resend HTTP [`Provider`].
pub struct ResendProvider {
    http: HttpClient,
    config: ResendConfig,
}

impl fmt::Debug for ResendProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResendProvider").field("config", &self.config).finish()
    }
}

impl ResendProvider {
    /// Construct a [`ResendProvider`] from `config`.
    pub fn new(config: ResendConfig) -> Self {
        let http = HttpClient::new().with_timeout(config.timeout).with_connect_timeout(config.connect_timeout);
        Self { http, config }
    }
}

#[async_trait]
impl Provider for ResendProvider {
    fn name(&self) -> &'static str {
        "resend"
    }

    async fn send(&self, email: &Email) -> Result<SendOutcome, ProviderError> {
        let encoded_bytes = email.attachment_base64_bytes();
        if encoded_bytes > MAX_ATTACHMENT_ENCODED_BYTES {
            return Err(ProviderError::ProviderRejected(format!(
                "Encoded attachment size ({encoded_bytes} bytes) exceeds Resend limit ({MAX_ATTACHMENT_ENCODED_BYTES} bytes)"
            )));
        }

        let has_html = !email.html.is_empty();
        let has_text = email.text.as_deref().is_some_and(|t| !t.is_empty());
        if !has_html && !has_text {
            return Err(ProviderError::ProviderRejected("Email must include an HTML or plain-text body".into()));
        }

        let mut payload = Map::new();
        payload.insert("from".into(), Value::String(email.from.formatted()));
        payload.insert("to".into(), Value::Array(email.to.iter().map(|r| Value::String(r.formatted())).collect()));
        if !email.cc.is_empty() {
            payload.insert("cc".into(), Value::Array(email.cc.iter().map(|r| Value::String(r.formatted())).collect()));
        }
        if !email.bcc.is_empty() {
            payload
                .insert("bcc".into(), Value::Array(email.bcc.iter().map(|r| Value::String(r.formatted())).collect()));
        }
        payload.insert("subject".into(), Value::String(email.subject.clone()));
        if has_html {
            payload.insert("html".into(), Value::String(email.html.clone()));
        }
        if let Some(text) = email.text.as_deref().filter(|t| !t.is_empty()) {
            payload.insert("text".into(), Value::String(text.to_owned()));
        }
        if let Some(reply_to) = email.effective_reply_to() {
            payload.insert("reply_to".into(), json!([reply_to.formatted()]));
        }
        if !email.headers.is_empty() {
            let headers: Map<String, Value> =
                email.headers.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect();
            payload.insert("headers".into(), Value::Object(headers));
        }
        if !email.attachments.is_empty() {
            let attachments: Vec<Value> = email
                .attachments
                .iter()
                .map(|att| {
                    json!({
                        "filename": att.name,
                        "content": BASE64.encode(&att.content),
                        "content_type": att.content_type,
                    })
                })
                .collect();
            payload.insert("attachments".into(), Value::Array(attachments));
        }

        let body_bytes = serde_json::to_vec(&Value::Object(payload))
            .map_err(|e| ProviderError::ProviderRejected(format!("Failed to serialize Resend payload: {e}")))?;

        let base = self.config.base_url.trim_end_matches('/');
        let url = format!("{base}/emails");

        let response = self
            .http
            .post(url)
            .bearer_auth(&self.config.api_key)
            .header("content-type", "application/json")
            .header("user-agent", &self.config.user_agent)
            .body(body_bytes)
            .send()
            .await
            .map_err(|e| ProviderError::Delivery(DeliveryFailure::new(e.to_string(), false, 0)))?;

        let status = response.status().as_u16();
        if (200..300).contains(&status) {
            return Ok(SendOutcome::success_for(email));
        }

        let parsed: Option<Value> = serde_json::from_slice(response.body()).ok();
        let raw_text = String::from_utf8_lossy(response.body());
        let message = extract_error_message(
            parsed.as_ref(),
            &raw_text,
            if status >= 500 { "Server error" } else { "Unknown error" },
        );

        if status == 400 || status == 422 {
            return Err(ProviderError::ProviderRejected(message));
        }

        let permanent = matches!(status, 401 | 403 | 404 | 413);
        Err(ProviderError::Delivery(DeliveryFailure::new(message, permanent, status)))
    }
}

fn extract_error_message(parsed: Option<&Value>, raw: &str, default: &str) -> String {
    if let Some(obj) = parsed.and_then(Value::as_object) {
        if let Some(msg) = obj.get("message").and_then(Value::as_str) {
            return msg.to_owned();
        }
        if let Some(err) = obj.get("error").and_then(Value::as_str) {
            return err.to_owned();
        }
    }
    if parsed.is_none() && !raw.is_empty() {
        return raw.to_owned();
    }
    default.to_owned()
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;
    use crate::message::Recipient;

    #[test]
    fn redacts_api_key_in_debug() {
        let cfg = ResendConfig::new("re_super_secret_key");
        let dbg = format!("{cfg:?}");
        assert!(!dbg.contains("re_super_secret_key"));
        assert!(dbg.contains("<redacted>"));
    }

    #[tokio::test]
    async fn maps_resend_422_and_empty_body_to_provider_rejected() {
        let provider = ResendProvider::new(ResendConfig::new("re_test"));
        let empty = Email::single(Recipient::new("noreply@example.com"), Recipient::new("ada@example.test"), "Hi", "");
        assert!(matches!(provider.send(&empty).await, Err(ProviderError::ProviderRejected(_))));

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            let _ = sock.read(&mut buf).await;
            let body = r#"{"message":"Invalid `to` field."}"#;
            let resp = format!(
                "HTTP/1.1 422 Unprocessable Entity\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = sock.write_all(resp.as_bytes()).await;
        });

        let provider =
            ResendProvider::new(ResendConfig::new("re_test").with_base_url(format!("http://127.0.0.1:{port}")));
        let email = Email::single(
            Recipient::named("noreply@appwrite.io", "Appwrite"),
            Recipient::named("bad@example.test", "Bad"),
            "Hi",
            "<p>Hi</p>",
        );

        let err = provider.send(&email).await.unwrap_err();
        assert!(matches!(err, ProviderError::ProviderRejected(msg) if msg.contains("Invalid `to` field.")));
    }
}
