//! Resend HTTP email transport (`POST /emails`).

use std::fmt;
use std::time::Duration;

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Map, Value, json};
use utopia_client::Client as HttpClient;

use crate::mail::Mail;
use crate::mailer::{DeliveryFailure, SendOutcome, Transport, TransportError};

/// Maximum total Base64-encoded attachment payload size allowed by Resend (40 MiB).
const MAX_ATTACHMENT_ENCODED_BYTES: usize = 40 * 1024 * 1024;
const DEFAULT_BASE_URL: &str = "https://api.resend.com";
const DEFAULT_USER_AGENT: &str = concat!("Utopia Emails/", env!("CARGO_PKG_VERSION"));
const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Configuration for [`ResendTransport`].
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

/// Resend HTTP [`Transport`].
pub struct ResendTransport {
    http: HttpClient,
    config: ResendConfig,
    batch: bool,
}

impl fmt::Debug for ResendTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResendTransport").field("config", &self.config).finish()
    }
}

impl ResendTransport {
    /// Construct a [`ResendTransport`] from `config`.
    pub fn new(config: ResendConfig) -> Self {
        let http = HttpClient::new().with_timeout(config.timeout).with_connect_timeout(config.connect_timeout);
        Self { http, config, batch: false }
    }

    /// PHP Messaging uses the batch API even for one primary address.
    /// Requests carrying attachments still go to /emails individually.
    pub fn with_batch_api(mut self) -> Self {
        self.batch = true;
        self
    }
}

#[async_trait]
impl Transport for ResendTransport {
    fn name(&self) -> &'static str {
        "resend"
    }

    async fn send(&self, mail: &Mail) -> Result<SendOutcome, TransportError> {
        if mail.to.is_empty() || mail.to.len() > 100 {
            return Err(TransportError::Rejected("Expected 1 to 100 To recipients".into()));
        }
        let encoded_bytes = mail.attachment_base64_bytes();
        if encoded_bytes > MAX_ATTACHMENT_ENCODED_BYTES {
            return Err(TransportError::Rejected(format!(
                "Encoded attachment size ({encoded_bytes} bytes) exceeds Resend limit ({MAX_ATTACHMENT_ENCODED_BYTES} bytes)"
            )));
        }

        let has_html = !mail.html.is_empty();
        let has_text = mail.text.as_deref().is_some_and(|t| !t.is_empty());
        if !has_html && !has_text {
            return Err(TransportError::Rejected("Email must include an HTML or plain-text body".into()));
        }

        let mut payload = Map::new();
        payload.insert("from".into(), Value::String(mail.from.formatted()));
        payload.insert("to".into(), json!([mail.to[0].formatted()]));
        if !mail.cc.is_empty() {
            payload.insert("cc".into(), Value::Array(mail.cc.iter().map(|r| Value::String(r.formatted())).collect()));
        }
        if !mail.bcc.is_empty() {
            payload.insert("bcc".into(), Value::Array(mail.bcc.iter().map(|r| Value::String(r.formatted())).collect()));
        }
        payload.insert("subject".into(), Value::String(mail.subject.clone()));
        if has_html {
            payload.insert("html".into(), Value::String(mail.html.clone()));
        }
        if let Some(text) = mail.text.as_deref().filter(|t| !t.is_empty()) {
            payload.insert("text".into(), Value::String(text.to_owned()));
        }
        if let Some(reply_to) = mail.effective_reply_to() {
            payload.insert("reply_to".into(), json!([reply_to.formatted()]));
        }
        if !mail.headers.is_empty() {
            let headers: Map<String, Value> =
                mail.headers.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect();
            payload.insert("headers".into(), Value::Object(headers));
        }
        if !mail.attachments.is_empty() {
            let attachments: Vec<Value> = mail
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

        if self.batch {
            // Preserve Messaging's insertion order without changing ordinary mail.
            for field in ["cc", "attachments", "bcc", "headers"] {
                if let Some(value) = payload.shift_remove(field) {
                    payload.insert(field.into(), value);
                }
            }
        }
        if self.batch || mail.to.len() > 1 {
            return self.multiple(mail, payload).await;
        }
        let response = self.post("emails", &Value::Object(payload), false).await?;
        let status = response.status().as_u16();
        if (200..300).contains(&status) {
            return Ok(SendOutcome::success_for(mail));
        }

        let parsed: Option<Value> = serde_json::from_slice(response.body()).ok();
        let raw_text = String::from_utf8_lossy(response.body());
        let message = extract_error_message(
            parsed.as_ref(),
            &raw_text,
            if status >= 500 { "Server error" } else { "Unknown error" },
        );

        if status == 400 || status == 422 {
            return Err(TransportError::Rejected(message));
        }

        let permanent = matches!(status, 401 | 403 | 404 | 413);
        Err(TransportError::Delivery(DeliveryFailure::new(message, permanent, status)))
    }
}

impl ResendTransport {
    async fn post(
        &self,
        path: &str,
        payload: &impl serde::Serialize,
        multi: bool,
    ) -> Result<utopia_client::Response<utopia_client::Bytes>, TransportError> {
        let body = if multi {
            php_std::json::to_vec(payload, php_std::json::Flags::NONE)
        } else {
            serde_json::to_vec(payload)
        }
        .map_err(|e| TransportError::Rejected(format!("Failed to serialize Resend payload: {e}")))?;
        let base = self.config.base_url.trim_end_matches('/');
        let mut request = self
            .http
            .post(format!("{base}/{path}"))
            .bearer_auth(&self.config.api_key)
            .header("content-type", "application/json");
        if multi {
            request = request.header("accept", "application/json");
        }
        let agent = if multi && self.config.user_agent == DEFAULT_USER_AGENT {
            "Appwrite Resend Message Sender"
        } else {
            &self.config.user_agent
        };
        super::send_request(request.header("user-agent", agent).body(body), multi).await
    }

    async fn multiple(&self, mail: &Mail, mut payload: Map<String, Value>) -> Result<SendOutcome, TransportError> {
        if !mail.attachments.is_empty() {
            // The batch API does not accept attachments. Reuse the encoded
            // files and change only the primary address for each POST.
            let mut results = Vec::with_capacity(mail.to.len());
            for to in &mail.to {
                payload.insert("to".into(), json!([to.formatted()]));
                let result = match self.post("emails", &payload, true).await {
                    Ok(reply) => {
                        let error = (!reply.status().is_success()).then_some("Resend rejected message");
                        super::batch_http_outcome(to, error, Some(reply.status().as_u16()))
                    }
                    Err(TransportError::Unconfirmed(_)) => unconfirmed(to),
                    Err(TransportError::Delivery(_)) => {
                        super::batch_http_outcome(to, Some("Resend request was not sent"), None)
                    }
                    Err(TransportError::Rejected(_)) => {
                        let mut result = super::batch_http_outcome(to, Some("Invalid Resend message"), None);
                        result.permanent = true;
                        result
                    }
                };
                results.push(result);
            }
            return Ok(super::report(results));
        }

        // Share every field except To. Flatten keeps each message independent.
        #[derive(serde::Serialize)]
        struct Message<'a> {
            from: &'a Value,
            to: [String; 1],
            #[serde(flatten)]
            fields: &'a Map<String, Value>,
        }
        let from = payload.shift_remove("from").ok_or_else(|| TransportError::Rejected("Missing sender".into()))?;
        payload.shift_remove("to");
        let fields = &payload;
        let messages: Vec<_> = mail.to.iter().map(|to| Message { from: &from, to: [to.formatted()], fields }).collect();
        let reply = self.post("emails/batch", &messages, true).await?;
        if reply.status().as_u16() == 422 {
            return Err(TransportError::Rejected("Resend rejected batch".into()));
        }
        let code = reply.status().as_u16();
        if !reply.status().is_success() {
            return Ok(super::report(
                mail.to
                    .iter()
                    .map(|to| super::batch_http_outcome(to, Some("Resend rejected batch"), Some(code)))
                    .collect(),
            ));
        }

        // Errors use original indices. The data array contains only successes,
        // in input order. A missing ID cannot establish delivery.
        let unknown = || TransportError::Unconfirmed("Invalid Resend batch reply".into());
        let body: Value = serde_json::from_slice(reply.body()).map_err(|_| unknown())?;
        let body = body.as_object().ok_or_else(unknown)?;
        let mut rejected = vec![false; mail.to.len()];
        if let Some(items) = body.get("errors") {
            for item in items.as_array().ok_or_else(unknown)? {
                let index = item["index"].as_u64().and_then(|i| usize::try_from(i).ok()).ok_or_else(unknown)?;
                let failed = rejected.get_mut(index).ok_or_else(unknown)?;
                if *failed {
                    return Err(unknown());
                }
                *failed = true;
            }
        }
        let mut data = body.get("data").and_then(Value::as_array).into_iter().flatten();
        let mut results = Vec::with_capacity(mail.to.len());
        for (to, failed) in mail.to.iter().zip(rejected) {
            if failed {
                results.push(super::batch_http_outcome(
                    to,
                    Some("Resend rejected message"),
                    self.batch.then_some(code),
                ));
            } else if data.next().and_then(|item| item["id"].as_str()).is_some_and(|id| !id.trim().is_empty()) {
                results.push(super::batch_http_outcome(to, None, None));
            } else {
                results.push(unconfirmed(to));
            }
        }
        if data.next().is_some() {
            return Err(unknown());
        }
        Ok(super::report(results))
    }
}

fn unconfirmed(to: &crate::Recipient) -> crate::RecipientOutcome {
    crate::RecipientOutcome {
        recipient: to.email.clone(),
        status: crate::DeliveryStatus::Unconfirmed,
        error: Some("Resend delivery unconfirmed".into()),
        code: None,
        permanent: false,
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
    use crate::mail::Recipient;

    #[test]
    fn redacts_api_key_in_debug() {
        let cfg = ResendConfig::new("re_super_secret_key");
        let dbg = format!("{cfg:?}");
        assert!(!dbg.contains("re_super_secret_key"));
        assert!(dbg.contains("<redacted>"));
    }

    #[tokio::test]
    async fn maps_resend_422_and_empty_body_to_rejected() {
        let transport = ResendTransport::new(ResendConfig::new("re_test"));
        let empty = Mail::single(Recipient::new("noreply@example.com"), Recipient::new("ada@example.test"), "Hi", "");
        assert!(matches!(transport.send(&empty).await, Err(TransportError::Rejected(_))));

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

        let transport =
            ResendTransport::new(ResendConfig::new("re_test").with_base_url(format!("http://127.0.0.1:{port}")));
        let mail = Mail::single(
            Recipient::named("noreply@appwrite.io", "Appwrite"),
            Recipient::named("bad@example.test", "Bad"),
            "Hi",
            "<p>Hi</p>",
        );

        let err = transport.send(&mail).await.unwrap_err();
        assert!(matches!(err, TransportError::Rejected(msg) if msg.contains("Invalid `to` field.")));
    }
}

#[cfg(test)]
mod tls;
