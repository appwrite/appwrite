use std::collections::BTreeMap;
use std::sync::Arc;

use appwrite_core::database::Project;
use appwrite_core::platform::State;
use appwrite_core::template::escape_html;
use appwrite_core::{Error, Result};
use serde_json::Value;
use utopia_database::datetime::Timestamp;
use utopia_dns::lookup::PublicHostname;
use utopia_emails::template::EmailRenderInput;
use utopia_emails::{
    Attachment, Mail, Mailer, NoUnsubscribe, Recipient as Mailbox, SendError, SmtpConfig, SmtpTransport,
    TemplateRegistry, Transport,
};
use utopia_smtp::HostValidator;
use utopia_span::Span;

use super::{Failure, Message, Recipient, php_string};

pub struct MailboxSender {
    pub platform: Option<Arc<dyn Transport>>,
    pub hostname: PublicHostname,
    pub templates: TemplateRegistry,
}

impl MailboxSender {
    pub async fn deliver(
        &self,
        state: &State,
        project: &Project,
        message: &Message<'_>,
        recipient: &Recipient,
    ) -> Result<bool, Failure> {
        let source = message.payload;
        let template = message.text("template");
        let project_smtp = [
            source.get("smtp"),
            (!matches!(template.as_str(), "alert" | "domain-verified")
                && project.smtp["enabled"].as_bool() == Some(true))
            .then_some(&project.smtp),
        ]
        .into_iter()
        .flatten()
        .find(|smtp| smtp.as_object().is_some_and(|fields| !fields.is_empty()));
        if project_smtp.is_none() && self.platform.is_none() {
            Span::add("email.skipped", "no_smtp");
            return Err(Error::internal("Skipped mail processing. No SMTP configuration has been set.").into());
        }
        let custom = project_smtp.is_some();
        let kind = if custom { "smtp" } else { "cloud" };
        Span::add("type", kind);

        let console = state.config.platform["consoleUrl"].as_str().unwrap_or_default();
        let mut variables = fields(&source["variables"]);
        variables.extend(fields(&source["templateParams"]));
        variables.insert("host".into(), console.to_owned());
        variables.insert("year".into(), Timestamp::now().format()[..4].to_owned());
        let mut raw = BTreeMap::from([("{{b}}".into(), "<strong>".into()), ("{{/b}}".into(), "</strong>".into())]);
        let unsubscribe = variables.get("unsubscribeUrl").map(String::as_str).unwrap_or_default();
        let unsubscribe_link = if unsubscribe.is_empty() {
            String::new()
        } else {
            format!(
                "<td style=\"color: #e8e9f0\"><div style=\"margin: 0 8px\">|</div></td><td><a href=\"{}\">Unsubscribe</a></td>",
                escape_html(unsubscribe)
            )
        };
        raw.insert("{{unsubscribeLink}}".into(), unsubscribe_link);
        let thread = &source["thread"];
        let reply = thread["reply"].as_bool() == Some(true);
        let original = thread["subject"].as_str().filter(|subject| !subject.is_empty());
        let subject = if let Some(original) = original.filter(|_| reply) {
            format!("Re: {original}")
        } else {
            message.text("subject")
        };
        let layout = source["bodyTemplate"].as_str().filter(|layout| !layout.is_empty()).unwrap_or(&template);
        let rendered = self
            .templates
            .render_email(&EmailRenderInput {
                subject: &subject,
                body: &message.text("body"),
                preview: &message.text("preview"),
                layout,
                vars: &variables,
                raw_tokens: &raw,
            })
            .map_err(|error| Error::internal(error.to_string()))?;

        let default_email = std::env::var("_APP_SYSTEM_EMAIL_ADDRESS")
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "team@appwrite.io".into());
        let default_name = std::env::var("_APP_SYSTEM_EMAIL_NAME")
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "Appwrite Server".into());
        let default_name = String::from_utf8_lossy(&php_std::encoding::urldecode(default_name.as_bytes())).into_owned();
        let smtp = project_smtp.unwrap_or(&Value::Null);
        let settings = &source["customMailOptions"];
        let from_email =
            present(settings, "senderEmail").or_else(|| smtp["senderEmail"].as_str()).unwrap_or(&default_email);
        let from_name =
            present(settings, "senderName").or_else(|| smtp["senderName"].as_str()).unwrap_or(&default_name);
        let (reply_email, reply_name) =
            if present(settings, "replyToEmail").or_else(|| present(settings, "replyToName")).is_some() {
                (
                    settings["replyToEmail"].as_str().unwrap_or(&default_email),
                    settings["replyToName"].as_str().unwrap_or(&default_name),
                )
            } else if custom {
                (
                    present(smtp, "replyToEmail")
                        .or_else(|| present(smtp, "replyTo"))
                        .or_else(|| smtp["senderEmail"].as_str())
                        .unwrap_or(&default_email),
                    present(smtp, "replyToName").or_else(|| smtp["senderName"].as_str()).unwrap_or(&default_name),
                )
            } else {
                (default_email.as_str(), default_name.as_str())
            };

        let mut mail = Mail::single(
            Mailbox::named(from_email, from_name),
            Mailbox::named(&recipient.address, message.text("name")),
            rendered.subject,
            rendered.body,
        )
        .with_reply_to(Some(Mailbox::named(reply_email, reply_name)));
        mail.headers = fields(&source["headers"]);
        if let Some(id) = present(thread, "id") {
            let domain = default_email.rsplit('@').next().unwrap_or_default();
            let reference = format!("<{id}@{domain}>");
            mail.headers.insert("References".into(), reference.clone());
            if reply {
                mail.headers.insert("In-Reply-To".into(), reference);
            }
        }
        if let Some(content) = present(&source["attachment"], "content") {
            let filename = source["attachment"]["filename"].as_str().unwrap_or("unknown.file");
            let content_type = source["attachment"]["type"].as_str().unwrap_or("plain/text");
            let content = php_std::encoding::base64_decode(content.as_bytes(), false).unwrap_or_default();
            mail.attachments.push(Attachment::new(filename, content_type, content));
        }
        mail.template = Some(if template.is_empty() { "unknown".into() } else { template });
        mail.origin = Some("internal".into());

        let result = if custom {
            let host = smtp["host"].as_str().unwrap_or_default();
            let addresses = HostValidator::new(&self.hostname)
                .addresses(host)
                .await
                .map_err(|error| Error::internal(format!("Error sending notification: {error}")))?;
            let port = smtp["port"]
                .as_u64()
                .or_else(|| smtp["port"].as_str()?.parse().ok())
                .and_then(|port| u16::try_from(port).ok())
                .filter(|port| *port > 0)
                .ok_or_else(|| Error::internal("Invalid notification SMTP port"))?;
            let transport = SmtpTransport::new(SmtpConfig {
                host: host.into(),
                port,
                addresses,
                x_mailer: "Appwrite Mailer".into(),
                username: php_string(&smtp["username"]),
                password: php_string(&smtp["password"]),
                secure: php_string(&smtp["secure"]),
                ..SmtpConfig::default()
            });
            Mailer::new(transport, NoUnsubscribe).send(&mail).await
        } else if let Some(transport) = &self.platform {
            Mailer::new(transport.clone(), NoUnsubscribe).send(&mail).await
        } else {
            return Ok(false);
        };
        match result {
            Ok(outcome) if outcome.delivered > 0 => Ok(true),
            Ok(outcome) => {
                let reason = outcome.results.first();
                let error = reason.and_then(|outcome| outcome.error.as_deref()).unwrap_or("Unknown error");
                Span::add("email.error", error);
                Err(Failure {
                    error: Error::internal(format!("Error sending notification: {error}")),
                    permanent: custom && reason.is_some_and(|outcome| outcome.permanent),
                })
            }
            Err(SendError::Validation(error)) => {
                Span::add("email.skipped", "invalid_address_or_name");
                Span::add("email.error", error.to_string());
                Ok(false)
            }
            Err(error) => Err(Error::internal(format!("Error sending notification: {error}")).into()),
        }
    }
}

fn fields(value: &Value) -> BTreeMap<String, String> {
    value.as_object().into_iter().flatten().map(|(key, value)| (key.to_owned(), php_string(value))).collect()
}

fn present<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value[key].as_str().filter(|text| !text.is_empty())
}
