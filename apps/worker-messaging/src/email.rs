//! Project email uses the recipient isolation and tracked sends in utopia-emails.
use crate::{accounting::Outcomes, text};
use serde_json::Value;
use std::sync::Arc;
use utopia_emails::{
    Attachment, BirdTransport, DeliveryStatus, Mail, Mailer, MailgunConfig, MailgunTransport, Recipient, ResendConfig,
    ResendTransport, SendError, SendGridConfig, SendGridTransport, SesTransport, SmtpConfig, SmtpTransport, Transport,
};
use utopia_messaging::{Failure, Status};
use utopia_smtp::{HostValidator, PublicHostname};

pub struct Email {
    pub transport: Arc<dyn Transport>,
    pub limit: usize,
    pub sender: Recipient,
    pub reply: Option<Recipient>,
}

#[derive(Default)]
pub struct Copies {
    pub cc: Vec<Recipient>,
    pub bcc: Vec<Recipient>,
    pub attachments: Vec<Attachment>,
}

impl Email {
    pub async fn new(name: &str, c: &Value, o: &Value, dns: &PublicHostname) -> Result<Self, &'static str> {
        let key = text(c, "apiKey");
        let bad = "Invalid email configuration";
        let transport: Arc<dyn Transport> = match name {
            "resend" => Arc::new(ResendTransport::new(ResendConfig::new(key)).with_batch_api()),
            "sendgrid" => Arc::new(SendGridTransport::new(SendGridConfig::new(key)).with_tracked_delivery()),
            "bird" => Arc::new(BirdTransport::new(key).map_err(|_| bad)?),
            "mailgun" => Arc::new(
                MailgunTransport::new(MailgunConfig::new(
                    key,
                    text(c, "domain"),
                    c["isEuRegion"].as_bool().unwrap_or(false),
                ))
                .with_tracked_delivery(),
            ),
            "ses" => Arc::new(
                SesTransport::new(
                    text(c, "accessKey"),
                    text(c, "secretKey"),
                    text(c, "region"),
                    c["sessionToken"].as_str(),
                )
                .map_err(|_| bad)?,
            ),
            "smtp" => {
                let host = text(c, "host");
                let addresses = HostValidator::new(dns).addresses(host).await.map_err(|_| bad)?;
                Arc::new(
                    SmtpTransport::new(SmtpConfig {
                        host: host.into(),
                        port: c["port"].as_u64().map(u16::try_from).transpose().map_err(|_| bad)?.unwrap_or(25),
                        username: text(c, "username").into(),
                        password: text(c, "password").into(),
                        secure: text(o, "encryption").into(),
                        auto_tls: o["autoTLS"].as_bool().unwrap_or(false),
                        x_mailer: text(o, "mailer").into(),
                        addresses,
                        keep_alive: false,
                        ..Default::default()
                    })
                    .with_blind_recipients(),
                )
            }
            _ => return Err(bad),
        };
        let limit = match name {
            "resend" | "bird" => 100,
            "ses" => 50,
            _ => 1000,
        };
        let reply = Some(Recipient::named(
            o["replyToEmail"].as_str().unwrap_or(text(o, "fromEmail")),
            o["replyToName"].as_str().unwrap_or(text(o, "fromName")),
        ));
        Ok(Self { transport, limit, sender: Recipient::named(text(o, "fromEmail"), text(o, "fromName")), reply })
    }

    fn build(&self, data: &Value, to: &[String], copies: &Copies, include_copies: bool) -> Mail {
        let html = data["html"].as_bool().unwrap_or(false);
        let content = text(data, "content");
        let mut mail = Mail::single(
            self.sender.clone(),
            Recipient::new(""),
            text(data, "subject"),
            if html { content } else { "" },
        )
        .with_attachments(copies.attachments.clone())
        .with_origin("external");
        if include_copies {
            mail = mail.with_cc(copies.cc.clone()).with_bcc(copies.bcc.clone());
        }
        mail.to = to.iter().map(Recipient::new).collect();
        if !html {
            mail.text = Some(content.into());
        }
        let address = text(data, "replyToEmail");
        let reply_name = text(data, "replyToName");
        mail.reply_to = if address.is_empty() {
            self.reply.clone()
        } else {
            Some(Recipient::named(address, self.reply.as_ref().map_or("", |r| r.name.as_str())))
        };
        if let Some(reply) = mail.reply_to.as_mut()
            && !reply_name.is_empty()
        {
            reply.name = reply_name.into();
        }
        mail
    }

    pub async fn send(&self, data: &Value, to: &[String], copies: &Copies, include_copies: bool) -> Outcomes {
        if !include_copies || to.len() <= 1 {
            return self.send_group(data, to, copies, include_copies).await;
        }
        // Some providers expand a batch into a message per To. Scope copies
        // to the first primary and retain one usage event for the whole batch.
        let first = self.send_group(data, &to[..1], copies, true).await;
        let mut rest = self.send_group(data, &to[1..], copies, false).await;
        rest.statuses.insert(0, first.statuses[0]);
        for index in &mut rest.exception {
            *index += 1;
        }
        rest
    }

    async fn send_group(&self, data: &Value, to: &[String], copies: &Copies, include_copies: bool) -> Outcomes {
        let mut exception = Vec::new();
        let mailer = Mailer::without_unsubscribe(self.transport.clone());
        let mut statuses = vec![Status::Unconfirmed("Unconfirmed delivery"); to.len()];
        let mut pending: Vec<usize> = (0..to.len()).collect();
        for attempt in 0..5 {
            let recipients: Vec<_> = pending.iter().map(|&i| to[i].clone()).collect();
            let mail = self.build(data, &recipients, copies, include_copies);
            let mut retry = Vec::new();
            match mailer.send(&mail).await {
                Ok(response) => {
                    let outcomes: std::collections::HashMap<_, _> =
                        response.results.iter().map(|r| (r.recipient.as_str(), r)).collect();
                    for i in pending {
                        let Some(r) = outcomes.get(to[i].as_str()) else { continue };
                        statuses[i] = match r.status {
                            DeliveryStatus::Success => Status::Success,
                            DeliveryStatus::Unconfirmed => Status::Unconfirmed("Unconfirmed delivery"),
                            DeliveryStatus::Failed
                                if matches!(r.code, Some(500..=599))
                                    && r.code != Some(503)
                                    && self.transport.name() != "smtp" =>
                            {
                                Status::Unconfirmed("Unconfirmed delivery")
                            }
                            DeliveryStatus::Failed => {
                                // A copy may have succeeded. Never include it in a second send.
                                if !r.permanent && matches!(r.code, None | Some(400 | 429 | 503)) && !include_copies {
                                    retry.push(i);
                                }
                                refused()
                            }
                        };
                    }
                }
                Err(SendError::Unconfirmed(_)) => {
                    exception = pending;
                    break;
                }
                Err(SendError::Delivery(e))
                    if (500..600).contains(&e.code) && e.code != 503 && self.transport.name() != "smtp" =>
                {
                    exception = pending;
                    break;
                }
                Err(SendError::Delivery(e)) if !e.permanent && matches!(e.code, 0 | 400 | 429 | 503) => {
                    for &i in &pending {
                        statuses[i] = refused();
                    }
                    if attempt == 4 {
                        exception = pending;
                        break;
                    }
                    retry = pending;
                }
                Err(_) => {
                    exception = pending;
                    for &i in &exception {
                        statuses[i] = refused();
                    }
                    break;
                }
            }
            if retry.is_empty() || attempt == 4 {
                break;
            }
            pending = retry;
            for &i in &pending {
                statuses[i] = Status::Unconfirmed("Unconfirmed delivery");
            }
            tokio::time::sleep(std::time::Duration::from_millis((1000 + rand::random_range(0..=100u64)) << attempt))
                .await;
        }
        Outcomes { statuses, exception }
    }
}
fn refused() -> Status {
    Status::Failure(Failure::rejected("Email delivery failed", ""))
}

use appwrite_core::database::documents::{Attributes, sequence_text};
use utopia_database::{Database, PermissionType, Query};

impl Copies {
    pub async fn load(db: &Database, project: &str, key: &str, data: &Value) -> Result<Self, &'static str> {
        let mut copies = Self::default();
        for (field, addresses) in [("cc", &mut copies.cc), ("bcc", &mut copies.bcc)] {
            let Some(ids) = data[field].as_array().filter(|a| !a.is_empty()) else { continue };
            let ids: Vec<_> = ids.iter().filter_map(Value::as_str).collect();
            let rows = db
                .find("targets", vec![Query::limit(ids.len() as i64), Query::equal("$id", ids)], PermissionType::Read)
                .await
                .map_err(|_| "Copy lookup failed")?;
            addresses.extend(rows.iter().map(|t| Recipient::new(t.string_or_empty("identifier"))));
        }
        let Some(items) = data["attachments"].as_array().filter(|a| !a.is_empty()) else { return Ok(copies) };
        let bad = "Failed to prepare attachment";
        let device = appwrite_storage::files(project).map_err(|_| bad)?;
        for item in items {
            let bucket = db.get_document("buckets", text(item, "bucketId"), vec![], false).await.map_err(|_| bad)?;
            if bucket.is_empty() {
                return Err("Storage bucket with the requested ID could not be found");
            }
            let collection = format!("bucket_{}", sequence_text(&bucket));
            let file = db.get_document(&collection, text(item, "fileId"), vec![], false).await.map_err(|_| bad)?;
            if file.is_empty() {
                return Err("Storage file with the requested ID could not be found");
            }
            let path = file.string_or_empty("path");
            if !device.exists(&path).await.map_err(|_| bad)? {
                return Err(bad);
            }
            let mime = file.string_or_empty("mimeType");
            let mime = if appwrite_storage::VIEWABLE.contains(&mime.as_str()) { &mime } else { "text/plain" };
            let bytes = appwrite_storage::read_attachment(key, device.clone(), &file, &path).await.map_err(|_| bad)?;
            copies.attachments.push(Attachment::new(file.string_or_empty("name"), mime, bytes));
        }
        Ok(copies)
    }
}
