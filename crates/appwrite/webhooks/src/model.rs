use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ActionContext;
use appwrite_core::response::{Render, dt};
use appwrite_core::{Error, ErrorType, Result};
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Query, Value};

pub(crate) const WEBHOOKS: &str = "webhooks";

/// A webhook without its credentials: neither the HTTP password nor the signature key leaves
/// the stored document.
pub(crate) struct Webhook {
    pub id: String,
    project: String,
    created_at: Option<Timestamp>,
    updated_at: Option<Timestamp>,
    name: String,
    description: String,
    url: String,
    events: Vec<String>,
    tls: bool,
    username: String,
    enabled: bool,
    logs: String,
    attempts: i64,
}

impl From<&Document> for Webhook {
    fn from(row: &Document) -> Self {
        Self {
            id: row.id().to_owned(),
            project: row.string_or_empty("projectInternalId"),
            created_at: row.datetime("$createdAt"),
            updated_at: row.datetime("$updatedAt"),
            name: row.string_or_empty("name"),
            description: row.string_or_empty("description"),
            url: row.string_or_empty("url"),
            events: row.strings("events"),
            tls: row.boolean("security").unwrap_or(true),
            username: row.string_or_empty("httpUser"),
            enabled: row.boolean("enabled").unwrap_or(true),
            logs: row.string_or_empty("logs"),
            attempts: match row.get("attempts") {
                Some(Value::Int(attempts)) => *attempts,
                _ => 0,
            },
        }
    }
}

impl Webhook {
    pub(crate) async fn load(ctx: &ActionContext<'_>, id: &str) -> Result<Self> {
        Ok(Self::from(&Self::row(ctx, id).await?))
    }

    pub(crate) async fn row(ctx: &ActionContext<'_>, id: &str) -> Result<Document> {
        let db = ctx.platform_db()?;
        let queries = vec![Query::equal("$id", [id]), Self::owned_by(&ctx.project().sequence)];
        let row = db.authorization().skip(db.find_one(WEBHOOKS, queries)).await?;
        if row.is_empty() {
            return Err(Error::new(ErrorType::WebhookNotFound));
        }

        Ok(row)
    }

    pub(crate) fn owned_by(project: &str) -> Query {
        Query::equal("projectInternalId", [project])
    }

    pub(crate) fn belongs_to(&self, project: &str) -> bool {
        !project.is_empty() && self.project == project
    }
}

pub(crate) struct WebhookModel {
    pub webhook: Webhook,
    pub render: Render,
    pub secret: Option<String>,
}

impl Serialize for WebhookModel {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let webhook = &self.webhook;
        let renamed = !self.render.before(1, 9, 1);
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("$id", &webhook.id)?;
        map.serialize_entry("$createdAt", &dt(&webhook.created_at))?;
        map.serialize_entry("$updatedAt", &dt(&webhook.updated_at))?;
        map.serialize_entry("name", &webhook.name)?;
        map.serialize_entry("description", &webhook.description)?;
        map.serialize_entry("url", &webhook.url)?;
        map.serialize_entry("events", &webhook.events)?;
        if renamed {
            map.serialize_entry("tls", &webhook.tls)?;
            map.serialize_entry("authUsername", &webhook.username)?;
            map.serialize_entry("authPassword", "")?;
            map.serialize_entry("secret", self.secret.as_deref().unwrap_or_default())?;
        }
        if !self.render.before(1, 5, 0) {
            map.serialize_entry("enabled", &webhook.enabled)?;
            map.serialize_entry("logs", &webhook.logs)?;
            map.serialize_entry("attempts", &webhook.attempts)?;
        }
        if !renamed {
            map.serialize_entry("security", &webhook.tls)?;
            map.serialize_entry("httpUser", &webhook.username)?;
            map.serialize_entry("httpPass", "")?;
            map.serialize_entry("signatureKey", self.secret.as_deref().unwrap_or_default())?;
        }
        map.end()
    }
}

#[derive(Serialize)]
pub(crate) struct WebhookList {
    pub total: i64,
    pub webhooks: Vec<WebhookModel>,
}
