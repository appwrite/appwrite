//! Mailgun HTTP email provider (`Utopia\Messaging\Adapter\Email\Mailgun`).

use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Map, Value};
use utopia_client::Client as HttpClient;

use crate::message::Email;
use crate::provider::{DeliveryFailure, Provider, ProviderError, SendOutcome};

/// Maximum total raw attachment size allowed by Mailgun (25 MiB).
const MAX_ATTACHMENT_BYTES: usize = 25 * 1024 * 1024;
const US_BASE_URL: &str = "https://api.mailgun.net";
const EU_BASE_URL: &str = "https://api.eu.mailgun.net";
const DEFAULT_USER_AGENT: &str = "Appwrite Mailgun Message Sender";
const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Configuration for [`MailgunProvider`].
#[derive(Debug, Clone)]
pub struct MailgunConfig {
    pub api_key: String,
    pub domain: String,
    pub base_url: String,
    pub user_agent: String,
    pub timeout: Duration,
    pub connect_timeout: Duration,
}

impl MailgunConfig {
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

    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }
}

/// Mailgun HTTP [`Provider`].
pub struct MailgunProvider {
    http: HttpClient,
    config: MailgunConfig,
}

impl MailgunProvider {
    pub fn new(config: MailgunConfig) -> Self {
        let http = HttpClient::new().with_timeout(config.timeout).with_connect_timeout(config.connect_timeout);
        Self { http, config }
    }
}

#[async_trait]
impl Provider for MailgunProvider {
    fn name(&self) -> &'static str {
        "mailgun"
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

        let boundary = random_boundary();
        let mut body = Vec::new();

        push_field(&mut body, &boundary, "from", &email.from.formatted());
        let to_joined = email.to.iter().map(|r| r.formatted()).collect::<Vec<_>>().join(",");
        push_field(&mut body, &boundary, "to", &to_joined);

        if !email.cc.is_empty() {
            let cc = email.cc.iter().map(|r| r.formatted()).collect::<Vec<_>>().join(",");
            push_field(&mut body, &boundary, "cc", &cc);
        }
        if !email.bcc.is_empty() {
            let bcc = email.bcc.iter().map(|r| r.formatted()).collect::<Vec<_>>().join(",");
            push_field(&mut body, &boundary, "bcc", &bcc);
        }

        push_field(&mut body, &boundary, "subject", &email.subject);
        if !email.html.is_empty() {
            push_field(&mut body, &boundary, "html", &email.html);
        }
        if let Some(text) = &email.text {
            push_field(&mut body, &boundary, "text", text);
        } else if email.html.is_empty() {
            push_field(&mut body, &boundary, "text", "");
        }

        if let Some(reply_to) = email.effective_reply_to() {
            push_field(&mut body, &boundary, "h:Reply-To", &reply_to.formatted());
        }

        for (name, value) in &email.headers {
            push_field(&mut body, &boundary, &format!("h:{name}"), value);
        }

        if email.to.len() > 1 {
            let mut vars = Map::new();
            for recipient in &email.to {
                vars.insert(recipient.email.clone(), Value::Object(Map::new()));
            }
            if let Ok(json_vars) = serde_json::to_string(&Value::Object(vars)) {
                push_field(&mut body, &boundary, "recipient-variables", &json_vars);
            }
        }

        for att in &email.attachments {
            push_file(&mut body, &boundary, "attachment", &att.name, &att.content_type, &att.content);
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
            .map_err(|e| ProviderError::Delivery(DeliveryFailure::new(e.to_string(), false, 0)))?;

        let status = response.status().as_u16();
        if (200..300).contains(&status) {
            return Ok(SendOutcome::success_for(email));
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
            return Err(ProviderError::ProviderRejected(message));
        }

        Err(ProviderError::Delivery(DeliveryFailure::new(message, false, status)))
    }
}

fn push_field(out: &mut Vec<u8>, boundary: &str, name: &str, value: &str) {
    out.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    out.extend_from_slice(
        format!("Content-Disposition: form-data; name=\"{}\"\r\n\r\n", escape_quotes(name)).as_bytes(),
    );
    out.extend_from_slice(value.as_bytes());
    out.extend_from_slice(b"\r\n");
}

fn push_file(out: &mut Vec<u8>, boundary: &str, field: &str, filename: &str, content_type: &str, bytes: &[u8]) {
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
}

fn escape_quotes(input: &str) -> String {
    input.replace('\\', "\\\\").replace('"', "\\\"")
}

fn random_boundary() -> String {
    let mut bytes = [0u8; 16];
    let _ = getrandom::fill(&mut bytes);
    let mut hex = String::with_capacity(40);
    hex.push_str("utopia-mg-");
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}
