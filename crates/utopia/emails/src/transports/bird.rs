//! Bird transactional and marketing email.
use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::STANDARD};
use php_std::json::{self, Flags};
use serde_json::{Value, json};
use utopia_client::Client;

use super::{content, outcome, public_client, report, validate_batch};
use crate::{Mail, Recipient, SendOutcome, Transport, TransportError};

const MAX_BYTES: usize = 20_000_000;

/// Bird's email classification.
#[derive(Clone, Copy, Default)]
pub enum BirdCategory {
    /// Service messages.
    #[default]
    Transactional,
    /// Marketing campaigns.
    Marketing,
}

/// A regional Bird sender. Each recipient gets a separate message.
pub struct BirdTransport {
    client: Client,
    endpoint: String,
    key: String,
    category: BirdCategory,
}

impl BirdTransport {
    /// Select the regional host from the bk_REGION_ key prefix.
    pub fn new(key: &str) -> Result<Self, TransportError> {
        let region = key
            .strip_prefix("bk_")
            .and_then(|s| s.split_once('_'))
            .map(|(r, _)| r.as_bytes())
            .filter(|r| {
                r.len() > 2 && r[..2].iter().all(u8::is_ascii_lowercase) && r[2..].iter().all(u8::is_ascii_digit)
            })
            .ok_or_else(|| TransportError::Rejected("Invalid Bird region".into()))?;
        let endpoint = format!("https://{}.platform.bird.com", String::from_utf8_lossy(region));
        Ok(Self { client: public_client(), endpoint, key: key.into(), category: BirdCategory::default() })
    }

    /// Override the transactional category.
    pub fn with_category(mut self, category: BirdCategory) -> Self {
        self.category = category;
        self
    }

    /// Supply a single-attempt client for testing.
    pub fn with_client(mut self, client: Client) -> Self {
        self.client = client;
        self
    }

    fn payload(&self, mail: &Mail, recipient: &Recipient, attachments: &[Value]) -> Value {
        let mut body = json!({
            "from":address(&mail.from),"to":[address(recipient)],"subject":mail.subject,
            (if mail.html.is_empty() {"text"} else {"html"}):content(mail),
            "category":match self.category{BirdCategory::Transactional=>"transactional",BirdCategory::Marketing=>"marketing"}
        });
        if let Some(reply) = mail.effective_reply_to() {
            body["reply_to"] = json!([address(reply)]);
        }
        for (field, items) in [("cc", &mail.cc), ("bcc", &mail.bcc)] {
            if !items.is_empty() {
                body[field] = Value::Array(items.iter().map(address).collect());
            }
        }
        if !mail.headers.is_empty() {
            body["headers"] = json!(mail.headers);
        }
        if !attachments.is_empty() {
            body["attachments"] = json!(attachments);
        }
        body
    }

    async fn submit(&self, batch: &[Value]) -> Result<(u16, bool), TransportError> {
        let (path, bytes) = if batch.len() == 1 {
            ("messages", encode(&batch[0])?)
        } else {
            ("batches", encode(&json!({"messages":batch}))?)
        };
        let request = self
            .client
            .post(format!("{}/v1/email/{path}", self.endpoint))
            .header("authorization", format!("Bearer {}", self.key))
            .header("user-agent", "Appwrite Bird Message Sender")
            .header("content-type", "application/json")
            .header("accept", "application/json")
            .body(bytes)
            .build()
            .map_err(|_| TransportError::Rejected("Invalid Bird request".into()))?;
        let response = self
            .client
            .send(request)
            .await
            .map_err(|_| TransportError::Unconfirmed("Bird delivery unconfirmed".into()))?;
        let status = response.status().as_u16();
        let split = status == 422
            && batch.len() > 1
            && serde_json::from_slice::<Value>(response.body()).is_ok_and(|v| v["error"]["param"] == "to");
        Ok((status, split))
    }
}

fn encode(value: &Value) -> Result<Vec<u8>, TransportError> {
    json::to_vec(value, Flags::NONE).map_err(|_| TransportError::Rejected("Invalid Bird payload".into()))
}

fn address(r: &Recipient) -> Value {
    if matches!(r.name.as_str(), "" | "0") { json!({"email":r.email}) } else { json!({"email":r.email,"name":r.name}) }
}

#[async_trait]
impl Transport for BirdTransport {
    fn name(&self) -> &'static str {
        "bird"
    }
    async fn send(&self, mail: &Mail) -> Result<SendOutcome, TransportError> {
        validate_batch(mail, 100)?;
        if content(mail).len() + mail.attachment_base64_bytes() > MAX_BYTES {
            return Err(TransportError::Rejected("Bird message exceeds 20000000 bytes".into()));
        }
        let files: Vec<_> = mail
            .attachments
            .iter()
            .map(|file| {
                json!({
                    "filename":file.name,"content":STANDARD.encode(&file.content),"content_type":file.content_type
                })
            })
            .collect();
        let size = encode(&self.payload(mail, &mail.to[0], &files))?.len() + 1024;
        let fitting = (MAX_BYTES / size).clamp(1, 100);
        let mut results = Vec::new();
        for recipients in mail.to.chunks(fitting) {
            let payloads: Vec<_> = recipients.iter().map(|r| self.payload(mail, r, &files)).collect();
            let (batch_status, split) = self.submit(&payloads).await?;
            for (recipient, payload) in recipients.iter().zip(&payloads) {
                // A 422 on "to" rejects the entire batch before queuing.
                let status = if split { self.submit(std::slice::from_ref(payload)).await?.0 } else { batch_status };
                if status == 422 && mail.to.len() == 1 {
                    return Err(TransportError::Rejected("Bird rejected the message".into()));
                }
                let error =
                    (!(200..300).contains(&status)).then(|| format!("Bird answered with HTTP status {status}."));
                results.push(outcome(recipient, error.as_deref()));
            }
        }
        Ok(report(results))
    }
}
