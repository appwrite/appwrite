//! Notification queue messages and delivery state shared by CE and Cloud.

use std::future::Future;

use appwrite_core::database::Project;
use appwrite_core::database::list_cache::md5;
use appwrite_core::template::{Template, strip_tags};
use appwrite_core::{Error, Result};
use serde_json::Value;
use utopia_database::Database;
use utopia_span::Span;

pub mod console;
mod ledger;
pub mod mail;
pub mod push;
pub mod runtime;
pub mod webhook;

pub struct Message<'a> {
    pub payload: &'a Value,
    pub id: Option<String>,
}

impl<'a> Message<'a> {
    pub fn new(payload: &'a Value) -> Result<Self> {
        if !payload.as_object().is_some_and(|fields| !fields.is_empty()) {
            return Err(Error::internal("Missing payload"));
        }
        let key = php_string(&payload["deduplicationKey"]);
        Ok(Self { payload, id: (!key.is_empty()).then(|| md5(&key)) })
    }

    pub fn text(&self, field: &str) -> String {
        php_string(&self.payload[field])
    }

    fn render(&self, field: &str) -> String {
        let value = self.text(field);
        if value.is_empty() {
            return value;
        }
        let params =
            self.payload.get("templateParams").filter(|params| !params.is_null()).unwrap_or(&self.payload["variables"]);
        let content = match (params.as_object(), Template::from_string(&value)) {
            (Some(params), Ok(mut template)) if !params.is_empty() => {
                for (key, value) in params {
                    template = template.param(&format!("{{{{{key}}}}}"), &php_string(value), true);
                }
                template.render()
            }
            _ => value,
        };
        strip_tags(&content).trim_matches([' ', '\t', '\n', '\r', '\0', '\u{b}']).to_owned()
    }

    pub fn title(&self) -> String {
        self.render("subject")
    }

    pub fn body(&self) -> String {
        let preview = self.render("preview");
        if preview.is_empty() { self.render("body") } else { preview }
    }

    fn recipients(&self, project: &Project) -> Result<Vec<Recipient>> {
        let recipients: Vec<Recipient> = match &self.payload["recipients"] {
            Value::Array(values) => values.iter().map(|value| Recipient::normalize(value, project)).collect(),
            Value::Object(values) => values.values().map(|value| Recipient::normalize(value, project)).collect(),
            _ => Vec::new(),
        };
        if !recipients.is_empty() {
            return Ok(recipients);
        }
        let address = self.text("recipient");
        if address.is_empty() {
            return Err(Error::internal("No recipients in payload"));
        }
        Ok(vec![Recipient::normalize(&serde_json::json!({"address": address, "channel": "email"}), project)])
    }
}

#[derive(Clone)]
pub struct Recipient {
    pub address: String,
    pub channel: String,
    pub signature_key: String,
    pub resource_type: String,
    pub resource_id: String,
    pub resource_internal_id: String,
    pub parent_resource_type: String,
    pub parent_resource_id: String,
    pub parent_resource_internal_id: String,
}

impl Recipient {
    fn normalize(value: &Value, project: &Project) -> Self {
        let text = |attribute: &str| php_string(&value[attribute]);
        let default = |attribute: &str, fallback: &str| {
            value.get(attribute).filter(|value| !value.is_null()).map(php_string).unwrap_or_else(|| fallback.to_owned())
        };
        let mut recipient = Self {
            address: text("address"),
            channel: text("channel"),
            signature_key: text("signatureKey"),
            resource_type: text("resourceType"),
            resource_id: text("resourceId"),
            resource_internal_id: text("resourceInternalId"),
            parent_resource_type: default("parentResourceType", "projects"),
            parent_resource_id: default("parentResourceId", &project.id),
            parent_resource_internal_id: default("parentResourceInternalId", &project.sequence),
        };
        if recipient.channel == "console" && recipient.resource_id.is_empty() {
            recipient.resource_type = "users".into();
            recipient.resource_id = recipient.address.clone();
        }
        recipient
    }

    fn validate(&self) -> Result<()> {
        self.validate_console()?;
        for (field, value) in [
            ("resourceType", &self.resource_type),
            ("resourceId", &self.resource_id),
            ("resourceInternalId", &self.resource_internal_id),
            ("parentResourceType", &self.parent_resource_type),
            ("parentResourceId", &self.parent_resource_id),
            ("parentResourceInternalId", &self.parent_resource_internal_id),
        ] {
            if value.is_empty() {
                return Err(Error::internal(format!("Missing notification {field}")));
            }
        }
        Ok(())
    }

    pub fn validate_console(&self) -> Result<()> {
        if self.channel == "console" && !appwrite_core::validators::uid().is_valid(&self.resource_id.as_str().into()) {
            return Err(Error::internal("Invalid console alert resourceId"));
        }
        Ok(())
    }
}

pub struct Failure {
    pub error: Error,
    pub permanent: bool,
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self { error, permanent: false }
    }
}

pub trait Dispatch {
    /// Returns true for accepted mail or webhooks that require a ledger write.
    fn deliver(
        &self,
        database: &Database,
        project: &Project,
        message: &Message<'_>,
        recipient: &Recipient,
    ) -> impl Future<Output = Result<bool, Failure>>;
}

pub async fn process(
    database: &Database,
    project: &Project,
    payload: &Value,
    dispatcher: &impl Dispatch,
) -> Result<(), Failure> {
    let message = Message::new(payload)?;
    let mut failure = None::<Failure>;
    for recipient in message.recipients(project)? {
        if let Some(id) = &message.id {
            recipient.validate()?;
            if ledger::exists(database, id, &recipient).await? {
                Span::add("dedup", "hit");
                Span::add("channel", recipient.channel.as_str());
                continue;
            }
        }
        let result = dispatcher.deliver(database, project, &message, &recipient).await;
        let result = match result {
            Ok(true) if message.id.is_some() => {
                ledger::claim(database, ledger::document(&message, &recipient, project)).await.map_err(Failure::from)
            }
            Ok(_) => Ok(false),
            Err(error) => Err(error),
        };
        if let Err(error) = result {
            Span::add("channel", recipient.channel.as_str());
            Span::add("channel.error", error.error.to_string());
            if failure.as_ref().is_none_or(|previous| previous.permanent && !error.permanent) {
                failure = Some(error);
            }
        }
    }
    failure.map_or(Ok(()), Err)
}

fn project_sequence(project: &Project) -> &str {
    if project.is_console() { "0" } else { &project.sequence }
}

fn php_string(value: &Value) -> String {
    php_std::Value::<php_std::Never>::from_json(value)
        .to_php_string()
        .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned())
        .unwrap_or_default()
}
