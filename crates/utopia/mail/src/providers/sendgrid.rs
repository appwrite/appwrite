//! SendGrid HTTP email provider (`POST /v3/mail/send`).

use std::fmt;
use std::time::Duration;

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Map, Value, json};
use utopia_client::Client as HttpClient;

use crate::message::{Email, Recipient};
use crate::provider::{DeliveryFailure, Provider, ProviderError, SendOutcome};

/// Maximum total Base64-encoded attachment payload size allowed by SendGrid (25 MiB).
const MAX_ATTACHMENT_ENCODED_BYTES: usize = 25 * 1024 * 1024;
const DEFAULT_BASE_URL: &str = "https://api.sendgrid.com";
const DEFAULT_USER_AGENT: &str = concat!("Utopia Mail/", env!("CARGO_PKG_VERSION"));
const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Configuration for [`SendGridProvider`].
///
/// Redacts `api_key` in [`fmt::Debug`].
#[derive(Clone)]
pub struct SendGridConfig {
    /// SendGrid API key (`SG....`, redacted in `Debug`).
    pub api_key: String,
    /// SendGrid API base URL (defaults to `https://api.sendgrid.com`).
    pub base_url: String,
    /// HTTP `User-Agent` header value.
    pub user_agent: String,
    /// Overall HTTP request timeout.
    pub timeout: Duration,
    /// TCP/TLS connect timeout.
    pub connect_timeout: Duration,
}

impl fmt::Debug for SendGridConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendGridConfig")
            .field("api_key", &"<redacted>")
            .field("base_url", &self.base_url)
            .field("user_agent", &self.user_agent)
            .field("timeout", &self.timeout)
            .field("connect_timeout", &self.connect_timeout)
            .finish()
    }
}

impl SendGridConfig {
    /// Create a [`SendGridConfig`] targeting `https://api.sendgrid.com`.
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            base_url: DEFAULT_BASE_URL.to_owned(),
            user_agent: DEFAULT_USER_AGENT.to_owned(),
            timeout: DEFAULT_REQUEST_TIMEOUT,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
        }
    }

    /// Override the SendGrid API base URL (e.g. for testing).
    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }
}

/// SendGrid HTTP [`Provider`].
pub struct SendGridProvider {
    http: HttpClient,
    config: SendGridConfig,
}

impl fmt::Debug for SendGridProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendGridProvider").field("config", &self.config).finish()
    }
}

impl SendGridProvider {
    /// Construct a [`SendGridProvider`] from `config`.
    pub fn new(config: SendGridConfig) -> Self {
        let http = HttpClient::new().with_timeout(config.timeout).with_connect_timeout(config.connect_timeout);
        Self { http, config }
    }
}

#[async_trait]
impl Provider for SendGridProvider {
    fn name(&self) -> &'static str {
        "sendgrid"
    }

    async fn send(&self, email: &Email) -> Result<SendOutcome, ProviderError> {
        let encoded_bytes = email.attachment_base64_bytes();
        if encoded_bytes > MAX_ATTACHMENT_ENCODED_BYTES {
            return Err(ProviderError::ProviderRejected(format!(
                "Encoded attachment size ({encoded_bytes} bytes) exceeds SendGrid limit ({MAX_ATTACHMENT_ENCODED_BYTES} bytes)"
            )));
        }

        let mut content = Vec::new();
        if let Some(text) = email.text.as_deref().filter(|t| !t.is_empty()) {
            content.push(json!({ "type": "text/plain", "value": text }));
        }
        if !email.html.is_empty() {
            content.push(json!({ "type": "text/html", "value": email.html }));
        }
        if content.is_empty() {
            return Err(ProviderError::ProviderRejected(
                "Email must include a non-empty HTML or plain-text body".into(),
            ));
        }

        let mut personalization = Map::new();
        personalization.insert("to".into(), Value::Array(email.to.iter().map(recipient_json).collect()));
        if !email.cc.is_empty() {
            personalization.insert("cc".into(), Value::Array(email.cc.iter().map(recipient_json).collect()));
        }
        if !email.bcc.is_empty() {
            personalization.insert("bcc".into(), Value::Array(email.bcc.iter().map(recipient_json).collect()));
        }
        if !email.headers.is_empty() {
            let headers: Map<String, Value> =
                email.headers.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect();
            personalization.insert("headers".into(), Value::Object(headers));
        }

        let mut payload = Map::new();
        payload.insert("personalizations".into(), Value::Array(vec![Value::Object(personalization)]));
        payload.insert("from".into(), recipient_json(&email.from));
        if let Some(reply_to) = email.effective_reply_to() {
            payload.insert("reply_to".into(), recipient_json(reply_to));
        }
        payload.insert("subject".into(), Value::String(email.subject.clone()));
        payload.insert("content".into(), Value::Array(content));

        if !email.attachments.is_empty() {
            let attachments: Vec<Value> = email
                .attachments
                .iter()
                .map(|att| {
                    json!({
                        "content": BASE64.encode(&att.content),
                        "type": att.content_type,
                        "filename": att.name,
                        "disposition": "attachment",
                    })
                })
                .collect();
            payload.insert("attachments".into(), Value::Array(attachments));
        }

        let body_bytes = serde_json::to_vec(&Value::Object(payload))
            .map_err(|e| ProviderError::ProviderRejected(format!("Failed to serialize SendGrid payload: {e}")))?;

        let base = self.config.base_url.trim_end_matches('/');
        let url = format!("{base}/v3/mail/send");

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
        let message = parsed
            .as_ref()
            .and_then(|v| v.get("errors"))
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(|e| e.get("message"))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| {
                let raw = String::from_utf8_lossy(response.body());
                if raw.is_empty() { format!("SendGrid HTTP {status}") } else { raw.into_owned() }
            });

        if status == 400 || status == 422 {
            return Err(ProviderError::ProviderRejected(message));
        }

        let permanent = matches!(status, 401 | 403 | 404 | 413);
        Err(ProviderError::Delivery(DeliveryFailure::new(message, permanent, status)))
    }
}

fn recipient_json(r: &Recipient) -> Value {
    if r.name.is_empty() { json!({ "email": r.email }) } else { json!({ "email": r.email, "name": r.name }) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_api_key_in_debug() {
        let cfg = SendGridConfig::new("SG.super_secret");
        let dbg = format!("{cfg:?}");
        assert!(!dbg.contains("SG.super_secret"));
        assert!(dbg.contains("<redacted>"));
    }

    #[tokio::test]
    async fn rejects_empty_body_instead_of_sending_invalid_sendgrid_payload() {
        let provider = SendGridProvider::new(SendGridConfig::new("SG.test"));
        let empty = Email::single(Recipient::new("sender@example.com"), Recipient::new("ada@example.com"), "Hi", "");
        assert!(matches!(provider.send(&empty).await, Err(ProviderError::ProviderRejected(_))));
    }
}
