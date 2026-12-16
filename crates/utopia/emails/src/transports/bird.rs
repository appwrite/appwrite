//! Bird transactional and marketing email.
use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::STANDARD};
use php_std::json::{self, Flags};
use serde_json::{Value, json};
use utopia_client::Client;

use super::{batch_http_outcome, content, http_outcome, public_client, report, unconfirmed, validate_batch};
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

    async fn submit(&self, batch: &[Payload<'_>]) -> Result<(u16, bool), TransportError> {
        let (path, bytes) = if batch.len() == 1 {
            ("messages", encode(&batch[0])?)
        } else {
            ("batches", encode(&Batch { messages: batch })?)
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
        let response = self.client.send_tracked(request).await.map_err(super::batch_error)?;
        let status = response.status().as_u16();
        let split = status == 422
            && batch.len() > 1
            && serde_json::from_slice::<Value>(response.body()).is_ok_and(|v| v["error"]["param"] == "to");
        Ok((status, split))
    }
}

#[derive(serde::Serialize)]
struct Batch<'a> {
    messages: &'a [Payload<'a>],
}

#[derive(serde::Serialize)]
struct Payload<'a> {
    from: Address<'a>,
    to: [Address<'a>; 1],
    subject: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    html: Option<&'a str>,
    category: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to: Option<[Address<'a>; 1]>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    cc: &'a [Address<'a>],
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    bcc: &'a [Address<'a>],
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    headers: &'a std::collections::BTreeMap<String, String>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    attachments: &'a [Value],
}

#[derive(Clone, Copy, serde::Serialize)]
struct Address<'a> {
    email: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
}

fn address(r: &Recipient) -> Address<'_> {
    Address { email: &r.email, name: (!matches!(r.name.as_str(), "" | "0")).then_some(&r.name) }
}

fn encode(value: &impl serde::Serialize) -> Result<Vec<u8>, TransportError> {
    json::to_vec(value, Flags::NONE).map_err(|_| TransportError::Rejected("Invalid Bird payload".into()))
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
        let cc: Vec<_> = mail.cc.iter().map(address).collect();
        let bcc: Vec<_> = mail.bcc.iter().map(address).collect();
        let payloads: Vec<_> = mail
            .to
            .iter()
            .map(|to| Payload {
                from: address(&mail.from),
                to: [address(to)],
                subject: &mail.subject,
                text: mail.html.is_empty().then_some(content(mail)),
                html: (!mail.html.is_empty()).then_some(&mail.html),
                category: match self.category {
                    BirdCategory::Transactional => "transactional",
                    BirdCategory::Marketing => "marketing",
                },
                reply_to: mail.effective_reply_to().map(|r| [address(r)]),
                cc: &cc,
                bcc: &bcc,
                headers: &mail.headers,
                attachments: &files,
            })
            .collect();
        let size = encode(&payloads[0])?.len() + 1024;
        let fitting = (MAX_BYTES / size).clamp(1, 100);
        let multi = mail.to.len() > 1;
        let outcome = if multi { batch_http_outcome } else { http_outcome };
        let mut results = Vec::with_capacity(mail.to.len());
        for (recipients, payloads) in mail.to.chunks(fitting).zip(payloads.chunks(fitting)) {
            let (batch_status, split) = match self.submit(payloads).await {
                Err(TransportError::Delivery(_)) if !results.is_empty() => {
                    results.extend(recipients.iter().map(super::not_sent));
                    continue;
                }
                Err(TransportError::Unconfirmed(_)) if multi => {
                    results.extend(recipients.iter().map(|to| unconfirmed(to, None)));
                    continue;
                }
                other => other?,
            };
            for (recipient, payload) in recipients.iter().zip(payloads) {
                // A 422 on "to" rejects the entire batch before queuing.
                let status = if split {
                    match self.submit(std::slice::from_ref(payload)).await {
                        Err(TransportError::Delivery(_)) if !results.is_empty() => {
                            results.push(super::not_sent(recipient));
                            continue;
                        }
                        Err(TransportError::Unconfirmed(_)) => {
                            results.push(unconfirmed(recipient, None));
                            continue;
                        }
                        other => other?.0,
                    }
                } else {
                    batch_status
                };
                if status == 422 && mail.to.len() == 1 {
                    return Err(TransportError::Rejected("Bird rejected the message".into()));
                }
                let error =
                    (!(200..300).contains(&status)).then(|| format!("Bird answered with HTTP status {status}."));
                results.push(outcome(recipient, error.as_deref(), Some(status)));
            }
        }
        Ok(report(results))
    }
}
