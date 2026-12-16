//! Amazon SES v2 bulk templates and raw MIME messages.
use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::STANDARD};
use php_std::json::{self, Flags};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use tokio::sync::Mutex;
use utopia_cdn::aws::Signature;
use utopia_client::Client;
use utopia_smtp::{Address, Attachment, Message};

use super::{batch_http_outcome, content, http_outcome, public_client, report, unconfirmed, validate_batch};
use crate::{DeliveryFailure, Mail, Recipient, RecipientOutcome, SendOutcome, Transport, TransportError};

const MAX_BYTES: usize = 10 * 1024 * 1024;

/// Amazon SES sender for up to 50 primary recipients.
pub struct SesTransport {
    client: Client,
    signer: Signature,
    region: String,
    ensured: Mutex<HashSet<String>>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "PascalCase")]
struct Bulk<'a> {
    from_email_address: String,
    default_content: &'a Value,
    bulk_email_entries: Vec<Entry<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to_addresses: Option<[String; 1]>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "PascalCase")]
struct Entry<'a> {
    destination: Destination<'a>,
    replacement_email_content: &'a Value,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "PascalCase")]
struct Destination<'a> {
    to_addresses: [&'a str; 1],
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    cc_addresses: &'a [String],
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    bcc_addresses: &'a [String],
}

struct Reply {
    status: u16,
    body: Value,
    kind: String,
}

impl Reply {
    fn success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    // SES also reports rate limits as HTTP 400. Preserve the actual status
    // while distinguishing this refusal from a malformed request.
    fn throttled(&self) -> bool {
        self.status == 400 && self.kind == "ThrottlingException"
    }

    fn send_outcome(&self, recipient: &Recipient, multi: bool) -> RecipientOutcome {
        let outcome = if multi { batch_http_outcome } else { http_outcome };
        let mut result = outcome(recipient, (!self.success()).then_some("SES rejected message"), Some(self.status));
        if self.throttled() {
            result.permanent = false;
        }
        result
    }

    fn missing_template(&self) -> bool {
        if !matches!(self.kind.as_str(), "NotFoundException" | "BadRequestException") {
            return false;
        }
        let text = self
            .body
            .get("message")
            .or_else(|| self.body.get("Message"))
            .unwrap_or(&self.body)
            .as_str()
            .unwrap_or_default()
            .to_ascii_lowercase();
        text.contains("template") && (text.contains("does not exist") || text.contains("not found"))
    }
}

fn rejected() -> TransportError {
    TransportError::Rejected("Invalid SES request".into())
}
fn unknown() -> TransportError {
    TransportError::Unconfirmed("SES delivery unconfirmed".into())
}

impl SesTransport {
    /// Configure a regional endpoint, optionally using temporary credentials.
    pub fn new(access: &str, secret: &str, region: &str, token: Option<&str>) -> Result<Self, TransportError> {
        if region.is_empty() || !region.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-') {
            return Err(rejected());
        }
        Ok(Self {
            client: public_client(),
            region: region.into(),
            signer: Signature::new(access, secret, token.filter(|t| !matches!(*t, "" | "0"))),
            ensured: Mutex::default(),
        })
    }

    /// Supply a single-attempt client for testing.
    pub fn with_client(mut self, client: Client) -> Self {
        self.client = client;
        self
    }

    async fn dispatch(&self, path: &str, payload: &impl serde::Serialize) -> Result<Reply, TransportError> {
        let host = format!("email.{}.amazonaws.com", self.region);
        let bytes = json::to_vec(payload, Flags::NONE).map_err(|_| rejected())?;
        let request = self
            .client
            .post(format!("https://{host}/v2/email/{path}"))
            .header("host", host)
            .header("user-agent", "Appwrite SES Message Sender")
            .header("content-type", "application/json")
            .header("accept", "application/json")
            .body(bytes)
            .build()
            .map_err(|_| rejected())?;
        let signed = self.signer.sign(request, "ses", &self.region, None).map_err(|_| rejected())?;
        let reply = self.client.send_tracked(signed).await.map_err(super::batch_error)?;
        let body: Value = serde_json::from_slice(reply.body())
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(reply.body()).into_owned()));
        let kind = reply
            .headers()
            .get("x-amzn-errortype")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(':').next())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| body.get("__type").or_else(|| body.get("code"))?.as_str()?.rsplit('#').next())
            .unwrap_or_default()
            .to_owned();
        Ok(Reply { status: reply.status().as_u16(), body, kind })
    }

    async fn ensure(&self, mail: &Mail, name: &str) -> Result<(), TransportError> {
        let mut ensured = self.ensured.lock().await;
        if ensured.contains(name) {
            return Ok(());
        }
        let template = json!({"TemplateName":name,"TemplateContent":{
            "Subject":mail.subject,(if mail.html.is_empty(){"Text"}else{"Html"}):content(mail)
        }});
        // Template creation cannot deliver mail. Retrying it is safe even if
        // the reply was lost, since AlreadyExists is a successful outcome.
        let failed =
            |code| TransportError::Delivery(DeliveryFailure::new("SES failed to create email template", false, code));
        let reply = match self.dispatch("templates", &template).await {
            Err(TransportError::Unconfirmed(_)) => return Err(failed(0)),
            other => other?,
        };
        if !reply.success() && reply.kind != "AlreadyExistsException" {
            if matches!(reply.status, 400 | 401 | 403) && !reply.throttled() {
                return Err(TransportError::Rejected("SES rejected template creation".into()));
            }
            return Err(failed(reply.status));
        }
        ensured.insert(name.into());
        Ok(())
    }

    async fn bulk(&self, mail: &Mail) -> Result<SendOutcome, TransportError> {
        let mut hash = Sha256::new();
        hash.update(mail.subject.as_bytes());
        hash.update([0]);
        hash.update(content(mail).as_bytes());
        hash.update([0, if mail.html.is_empty() { b'0' } else { b'1' }]);
        let name = format!("utopia-{}", &format!("{:x}", hash.finalize())[..57]);
        let mut pending: Vec<_> = (0..mail.to.len()).collect();
        let multi = mail.to.len() > 1;
        let outcome = if multi { batch_http_outcome } else { http_outcome };
        let mut results = vec![None; mail.to.len()];
        let cc: Vec<_> = mail.cc.iter().map(Recipient::formatted).collect();
        let bcc: Vec<_> = mail.bcc.iter().map(Recipient::formatted).collect();
        let mut default_content = json!({"Template":{"TemplateName":name,"TemplateData":"{}"}});
        if !mail.headers.is_empty() {
            default_content["Template"]["Headers"] =
                Value::Array(mail.headers.iter().map(|(k, v)| json!({"Name":k,"Value":v})).collect());
        }
        let replacement = json!({"ReplacementTemplate":{"ReplacementTemplateData":"{}"}});
        for attempt in 0..2 {
            let body = Bulk {
                from_email_address: mail.from.formatted(),
                default_content: &default_content,
                bulk_email_entries: pending
                    .iter()
                    .map(|&i| Entry {
                        destination: Destination {
                            to_addresses: [&mail.to[i].email],
                            cc_addresses: &cc,
                            bcc_addresses: &bcc,
                        },
                        replacement_email_content: &replacement,
                    })
                    .collect(),
                reply_to_addresses: mail.effective_reply_to().map(|r| [r.formatted()]),
            };
            let reply = match self.dispatch("outbound-bulk-emails", &body).await {
                // Only the pending subset was unsent. Never replay prior successes
                // or recipients whose first result was missing.
                Err(TransportError::Delivery(_)) if pending.len() < mail.to.len() => {
                    for &i in &pending {
                        results[i] = Some(super::not_sent(&mail.to[i]));
                    }
                    break;
                }
                Err(TransportError::Unconfirmed(_)) if multi => break,
                other => other?,
            };
            // Ignore embedded entries on a failed batch HTTP request.
            let entries = reply.body["BulkEmailEntryResults"]
                .as_array()
                .filter(|_| reply.success() || (!multi && !reply.throttled()));
            if let Some(items) = entries {
                let mut missing = Vec::new();
                for (position, &i) in pending.iter().enumerate() {
                    let reason = match items.get(position).and_then(|item| item["Status"].as_str()) {
                        Some("SUCCESS") => None,
                        Some("TEMPLATE_NOT_FOUND" | "TEMPLATE_DOES_NOT_EXIST") if attempt == 0 => {
                            missing.push(i);
                            continue;
                        }
                        Some("") | None if multi => continue,
                        Some("") | None => return Err(unknown()),
                        Some("ACCOUNT_THROTTLED") => Some("SES account throttled"),
                        Some("ACCOUNT_SENDING_PAUSED") => Some("SES sending paused"),
                        Some("MAIL_FROM_DOMAIN_NOT_VERIFIED") => Some("SES sender domain not verified"),
                        Some(_) => Some("SES rejected message"),
                    };
                    results[i] = Some(outcome(&mail.to[i], reason, None));
                }
                pending = missing;
            } else if reply.success() {
                if multi {
                    break;
                }
                return Err(unknown());
            } else if attempt == 1 || (multi && !matches!(reply.status, 400 | 404)) || !reply.missing_template() {
                for &i in &pending {
                    results[i] = Some(reply.send_outcome(&mail.to[i], multi));
                }
                break;
            }
            if pending.is_empty() || attempt == 1 {
                break;
            }
            if let Err(error) = self.ensure(mail, &name).await {
                // A whole-call retry would duplicate accepted destinations.
                let refused = results.iter().flatten().filter(|r| r.status == crate::DeliveryStatus::Failed).count();
                if refused + pending.len() == mail.to.len() {
                    return Err(error);
                }
                for &i in &pending {
                    let mut failure = outcome(&mail.to[i], Some("SES template unavailable"), None);
                    failure.permanent = matches!(error, TransportError::Rejected(_));
                    results[i] = Some(failure);
                }
                break;
            }
        }
        Ok(report(
            mail.to
                .iter()
                .zip(results)
                .map(|(recipient, result)| result.unwrap_or_else(|| unconfirmed(recipient, None)))
                .collect(),
        ))
    }

    async fn raw(&self, mail: &Mail) -> Result<SendOutcome, TransportError> {
        if mail.attachment_bytes() > MAX_BYTES {
            return Err(rejected());
        }
        let multi = mail.to.len() > 1;
        let mut results = Vec::new();
        // Raw MIME contains the visible CC header. Blind copies belong only
        // in the SES envelope, using the same address rules as bulk sends.
        let cc: Vec<_> = mail.cc.iter().map(Recipient::formatted).collect();
        let bcc: Vec<_> = mail.bcc.iter().map(Recipient::formatted).collect();
        for recipient in &mail.to {
            let mime = match mime(mail, recipient) {
                Ok(bytes) if bytes.len() <= MAX_BYTES => bytes,
                invalid => {
                    let reason =
                        if invalid.is_err() { "Invalid MIME message" } else { "MIME message exceeds SES limit" };
                    let mut failure = http_outcome(recipient, Some(reason), None);
                    failure.permanent = true;
                    results.push(failure);
                    continue;
                }
            };
            let destination = Destination { to_addresses: [&recipient.email], cc_addresses: &cc, bcc_addresses: &bcc };
            let mut payload = json!({"FromEmailAddress":mail.from.formatted(),
                "Destination":destination,"Content":{"Raw":{"Data":STANDARD.encode(mime)}}});
            reply_to(mail, &mut payload);
            let reply = match self.dispatch("outbound-emails", &payload).await {
                Err(TransportError::Delivery(_)) if !results.is_empty() => {
                    results.push(super::not_sent(recipient));
                    continue;
                }
                Err(TransportError::Unconfirmed(_)) if multi => {
                    results.push(unconfirmed(recipient, None));
                    continue;
                }
                other => other?,
            };
            results.push(reply.send_outcome(recipient, multi));
        }
        Ok(report(results))
    }
}

fn reply_to(mail: &Mail, body: &mut Value) {
    if let Some(reply) = mail.effective_reply_to() {
        body["ReplyToAddresses"] = json!([reply.formatted()]);
    }
}

fn mime(mail: &Mail, to: &Recipient) -> utopia_smtp::Result<Vec<u8>> {
    let address = |r: &Recipient| Address::new(&r.email, &r.name);
    let mut builder = Message::builder(address(&mail.from)?)
        .to(address(to)?)
        .subject(&mail.subject)
        .text(mail.plain_text())
        .headers(mail.headers.clone());
    if !mail.html.is_empty() {
        builder = builder.html(&mail.html);
    }
    for cc in &mail.cc {
        builder = builder.cc(address(cc)?);
    }
    if let Some(reply) = mail.effective_reply_to() {
        builder = builder.reply_to(address(reply)?);
    }
    for file in &mail.attachments {
        builder = builder.attachment(Attachment::new(file.content.clone(), &file.name, &file.content_type)?);
    }
    builder.build()?.to_bytes()
}

#[async_trait]
impl Transport for SesTransport {
    fn name(&self) -> &'static str {
        "ses"
    }
    async fn send(&self, mail: &Mail) -> Result<SendOutcome, TransportError> {
        validate_batch(mail, 50)?;
        if mail.attachments.is_empty() { self.bulk(mail).await } else { self.raw(mail).await }
    }
}
