//! Resend HTTP email provider (`Utopia\Messaging\Adapter\Email\Resend`).

use std::time::Duration;

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Map, Value, json};
use utopia_client::Client as HttpClient;

use crate::message::Email;
use crate::provider::{DeliveryFailure, Provider, ProviderError, SendOutcome};

/// Maximum total raw attachment size allowed by Resend (40 MiB).
const MAX_ATTACHMENT_BYTES: usize = 40 * 1024 * 1024;
const DEFAULT_BASE_URL: &str = "https://api.resend.com";
const DEFAULT_USER_AGENT: &str = "Appwrite Resend Message Sender";
const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Configuration for [`ResendProvider`].
#[derive(Debug, Clone)]
pub struct ResendConfig {
    pub api_key: String,
    pub base_url: String,
    pub user_agent: String,
    pub timeout: Duration,
    pub connect_timeout: Duration,
}

impl ResendConfig {
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            base_url: DEFAULT_BASE_URL.to_owned(),
            user_agent: DEFAULT_USER_AGENT.to_owned(),
            timeout: DEFAULT_REQUEST_TIMEOUT,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
        }
    }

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

impl ResendProvider {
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
        let attachment_bytes = email.attachment_bytes();
        if attachment_bytes > MAX_ATTACHMENT_BYTES {
            return Err(ProviderError::Delivery(DeliveryFailure::new(
                format!("Total attachment size exceeds {MAX_ATTACHMENT_BYTES} bytes"),
                false,
                0,
            )));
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
        if !email.html.is_empty() {
            payload.insert("html".into(), Value::String(email.html.clone()));
        }
        if let Some(text) = &email.text {
            payload.insert("text".into(), Value::String(text.clone()));
        }

        if let Some(reply_to) = email.effective_reply_to() {
            payload.insert("reply_to".into(), json!([reply_to.formatted()]));
        }

        if !email.headers.is_empty() {
            let headers: Map<String, Value> =
                email.headers.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect();
            payload.insert("headers".into(), Value::Object(headers));
        }

        let has_attachments = !email.attachments.is_empty();
        if has_attachments {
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

        let base = self.config.base_url.trim_end_matches('/');
        let (url, body_value) = if has_attachments {
            (format!("{base}/emails"), Value::Object(payload))
        } else {
            (format!("{base}/emails/batch"), Value::Array(vec![Value::Object(payload)]))
        };

        let body_bytes = serde_json::to_vec(&body_value).map_err(|e| {
            ProviderError::Delivery(DeliveryFailure::new(format!("Failed to serialize Resend payload: {e}"), false, 0))
        })?;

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
        let parsed: Option<Value> = serde_json::from_slice(response.body()).ok();
        let raw_text = String::from_utf8_lossy(response.body());

        if status == 422 {
            return Err(ProviderError::ProviderRejected(extract_error_message(
                parsed.as_ref(),
                &raw_text,
                "Unprocessable request",
            )));
        }

        if has_attachments {
            if (200..300).contains(&status) {
                return Ok(SendOutcome::success_for(email));
            }
            let default = if status >= 500 { "Server error" } else { "Unknown error" };
            return Err(ProviderError::Delivery(DeliveryFailure::new(
                extract_error_message(parsed.as_ref(), &raw_text, default),
                false,
                status,
            )));
        }

        if status == 200 {
            if let Some(errors) = parsed.as_ref().and_then(|v| v.get("errors")).and_then(Value::as_array)
                && !errors.is_empty()
            {
                let msg = errors
                    .iter()
                    .find(|e| e.get("index").and_then(Value::as_u64) == Some(0))
                    .and_then(|e| e.get("message"))
                    .and_then(Value::as_str)
                    .unwrap_or("Unknown error");
                return Err(ProviderError::Delivery(DeliveryFailure::new(msg, false, status)));
            }
            return Ok(SendOutcome::success_for(email));
        }

        let default = if status >= 500 { "Server error" } else { "Unknown error" };
        Err(ProviderError::Delivery(DeliveryFailure::new(
            extract_error_message(parsed.as_ref(), &raw_text, default),
            false,
            status,
        )))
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

    #[tokio::test]
    async fn maps_resend_422_to_provider_rejected() {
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
