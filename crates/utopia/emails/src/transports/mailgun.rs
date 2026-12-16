//! Mailgun HTTP email transport (`POST /v3/{domain}/messages`).

use std::fmt;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Map, Value};
use utopia_client::Client as HttpClient;
use utopia_smtp::mime::random_hex;

use crate::mail::Mail;
use crate::mailer::{DeliveryFailure, SendOutcome, Transport, TransportError};

/// Maximum total raw attachment size allowed by Mailgun (25 MiB).
const MAX_ATTACHMENT_BYTES: usize = 25 * 1024 * 1024;
const US_BASE_URL: &str = "https://api.mailgun.net";
const EU_BASE_URL: &str = "https://api.eu.mailgun.net";
const DEFAULT_USER_AGENT: &str = concat!("Utopia Emails/", env!("CARGO_PKG_VERSION"));
const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Configuration for [`MailgunTransport`].
///
/// Redacts `api_key` in [`fmt::Debug`].
#[derive(Clone)]
pub struct MailgunConfig {
    /// Mailgun API key (redacted in `Debug`).
    pub api_key: String,
    /// Mailgun sending domain (e.g. `mg.example.com`).
    pub domain: String,
    /// Mailgun API base URL (US or EU).
    pub base_url: String,
    /// HTTP `User-Agent` header value.
    pub user_agent: String,
    /// Overall HTTP request timeout.
    pub timeout: Duration,
    /// TCP/TLS connect timeout.
    pub connect_timeout: Duration,
}

impl fmt::Debug for MailgunConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MailgunConfig")
            .field("api_key", &"<redacted>")
            .field("domain", &self.domain)
            .field("base_url", &self.base_url)
            .field("user_agent", &self.user_agent)
            .field("timeout", &self.timeout)
            .field("connect_timeout", &self.connect_timeout)
            .finish()
    }
}

impl MailgunConfig {
    /// Create a [`MailgunConfig`] targeting the US or EU Mailgun endpoint.
    pub fn new(api_key: impl Into<String>, domain: impl Into<String>, is_eu: bool) -> Self {
        Self {
            api_key: api_key.into(),
            domain: domain.into(),
            base_url: if is_eu { EU_BASE_URL.to_owned() } else { US_BASE_URL.to_owned() },
            user_agent: DEFAULT_USER_AGENT.to_owned(),
            timeout: DEFAULT_REQUEST_TIMEOUT,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
        }
    }

    /// Override the Mailgun API base URL (e.g. for testing).
    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }
}

/// Mailgun HTTP [`Transport`].
pub struct MailgunTransport {
    http: HttpClient,
    config: MailgunConfig,
}

impl fmt::Debug for MailgunTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MailgunTransport").field("config", &self.config).finish()
    }
}

impl MailgunTransport {
    /// Construct a [`MailgunTransport`] from `config`.
    pub fn new(config: MailgunConfig) -> Self {
        let http = HttpClient::new().with_timeout(config.timeout).with_connect_timeout(config.connect_timeout);
        Self { http, config }
    }

    /// Replace the HTTP client, including its timeouts. Use a single-attempt
    /// client so a lost response never triggers an implicit second POST.
    pub fn with_client(mut self, client: HttpClient) -> Self {
        self.http = client;
        self
    }
}

#[async_trait]
impl Transport for MailgunTransport {
    fn name(&self) -> &'static str {
        "mailgun"
    }

    async fn send(&self, mail: &Mail) -> Result<SendOutcome, TransportError> {
        validate_domain(&self.config.domain)?;

        let attachment_bytes = mail.attachment_bytes();
        if attachment_bytes > MAX_ATTACHMENT_BYTES {
            return Err(TransportError::Rejected(format!(
                "Total attachment size ({attachment_bytes} bytes) exceeds Mailgun limit ({MAX_ATTACHMENT_BYTES} bytes)"
            )));
        }

        let hex =
            random_hex(16).map_err(|e| TransportError::Delivery(DeliveryFailure::new(e.to_string(), false, 0)))?;
        let boundary = format!("utopia-mg-{hex}");
        let mut body = Vec::new();

        push_field(&mut body, &boundary, "from", &mail.from.formatted())?;
        let to_joined = mail.to.iter().map(|r| r.formatted()).collect::<Vec<_>>().join(",");
        push_field(&mut body, &boundary, "to", &to_joined)?;

        if !mail.cc.is_empty() {
            let cc = mail.cc.iter().map(|r| r.formatted()).collect::<Vec<_>>().join(",");
            push_field(&mut body, &boundary, "cc", &cc)?;
        }
        if !mail.bcc.is_empty() {
            let bcc = mail.bcc.iter().map(|r| r.formatted()).collect::<Vec<_>>().join(",");
            push_field(&mut body, &boundary, "bcc", &bcc)?;
        }

        push_field(&mut body, &boundary, "subject", &mail.subject)?;
        if !mail.html.is_empty() {
            push_field(&mut body, &boundary, "html", &mail.html)?;
        }
        if let Some(text) = mail.text.as_deref().filter(|t| !t.is_empty()) {
            push_field(&mut body, &boundary, "text", text)?;
        } else if mail.html.is_empty() {
            return Err(TransportError::Rejected("Email must include an HTML or plain-text body".into()));
        }

        if let Some(reply_to) = mail.effective_reply_to() {
            push_field(&mut body, &boundary, "h:Reply-To", &reply_to.formatted())?;
        }

        for (name, value) in &mail.headers {
            push_field(&mut body, &boundary, &format!("h:{name}"), value)?;
        }

        if mail.to.len() > 1 {
            let mut vars = Map::new();
            for recipient in &mail.to {
                vars.insert(recipient.email.clone(), Value::Object(Map::new()));
            }
            if let Ok(json_vars) = serde_json::to_string(&Value::Object(vars)) {
                push_field(&mut body, &boundary, "recipient-variables", &json_vars)?;
            }
        }

        for att in &mail.attachments {
            push_file(&mut body, &boundary, "attachment", &att.name, &att.content_type, &att.content)?;
        }

        body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());

        let base = self.config.base_url.trim_end_matches('/');
        let url = format!("{base}/v3/{}/messages", self.config.domain);

        let response = self
            .http
            .post(url)
            .basic_auth("api", &self.config.api_key)
            .header("content-type", format!("multipart/form-data; boundary={boundary}"))
            .header("user-agent", &self.config.user_agent)
            .body(body)
            .send()
            .await
            .map_err(|e| TransportError::Delivery(DeliveryFailure::new(e.to_string(), false, 0)))?;

        let status = response.status().as_u16();
        if (200..300).contains(&status) {
            return Ok(SendOutcome::success_for(mail));
        }

        let parsed: Option<Value> = serde_json::from_slice(response.body()).ok();
        let message =
            parsed.as_ref().and_then(|v| v.get("message")).and_then(Value::as_str).map(str::to_owned).unwrap_or_else(
                || {
                    let raw = String::from_utf8_lossy(response.body());
                    if raw.is_empty() { format!("Mailgun HTTP {status}") } else { raw.into_owned() }
                },
            );

        if status == 400 || status == 422 {
            return Err(TransportError::Rejected(message));
        }

        let permanent = matches!(status, 401 | 403 | 404 | 413);
        Err(TransportError::Delivery(DeliveryFailure::new(message, permanent, status)))
    }
}

fn validate_domain(domain: &str) -> Result<(), TransportError> {
    if domain.is_empty()
        || domain.contains("..")
        || !domain.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
    {
        return Err(TransportError::Rejected(format!("Invalid Mailgun domain: {domain:?}")));
    }
    Ok(())
}

fn reject_ctl(value: &str, label: &str) -> Result<(), TransportError> {
    if value.bytes().any(|b| b < 0x20 || b == 0x7F) {
        return Err(TransportError::Rejected(format!("Mailgun {label} must not contain control characters")));
    }
    Ok(())
}

fn push_field(out: &mut Vec<u8>, boundary: &str, name: &str, value: &str) -> Result<(), TransportError> {
    reject_ctl(name, "field name")?;
    out.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    out.extend_from_slice(
        format!("Content-Disposition: form-data; name=\"{}\"\r\n\r\n", escape_quotes(name)).as_bytes(),
    );
    out.extend_from_slice(value.as_bytes());
    out.extend_from_slice(b"\r\n");
    Ok(())
}

fn push_file(
    out: &mut Vec<u8>,
    boundary: &str,
    field: &str,
    filename: &str,
    content_type: &str,
    bytes: &[u8],
) -> Result<(), TransportError> {
    reject_ctl(field, "file field")?;
    reject_ctl(filename, "attachment filename")?;
    reject_ctl(content_type, "attachment content-type")?;
    out.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    out.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\nContent-Type: {content_type}\r\n\r\n",
            escape_quotes(field),
            escape_quotes(filename)
        )
        .as_bytes(),
    );
    out.extend_from_slice(bytes);
    out.extend_from_slice(b"\r\n");
    Ok(())
}

fn escape_quotes(input: &str) -> String {
    input.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::Recipient;

    #[test]
    fn redacts_api_key_and_rejects_domain_traversal() {
        let cfg = MailgunConfig::new("mg-secret-key", "mg.example.com", false);
        let dbg = format!("{cfg:?}");
        assert!(!dbg.contains("mg-secret-key"));
        assert!(dbg.contains("<redacted>"));

        assert!(validate_domain("mg.example.com").is_ok());
        assert!(validate_domain("../evil/path").is_err());
        assert!(validate_domain("mg.example.com?x=1").is_err());
    }

    #[tokio::test]
    async fn rejects_invalid_domain_and_empty_body() {
        let mail = Mail::single(Recipient::new("sender@example.com"), Recipient::new("ada@example.com"), "Hi", "");
        let bad_domain = MailgunTransport::new(MailgunConfig::new("k", "../bad", false));
        assert!(matches!(bad_domain.send(&mail).await, Err(TransportError::Rejected(_))));

        let empty_body = MailgunTransport::new(MailgunConfig::new("k", "mg.example.com", false));
        assert!(matches!(empty_body.send(&mail).await, Err(TransportError::Rejected(_))));
    }
}
