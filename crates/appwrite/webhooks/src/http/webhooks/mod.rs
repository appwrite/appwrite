use crate::model::{WEBHOOKS, Webhook, WebhookModel};
use appwrite_core::Result;
use appwrite_core::database::collections;
use appwrite_core::database::{documents, documents::Attributes};
use appwrite_core::platform::params::{AliasedQueries, Bool, Input, Parameter, QueryList, Text};
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::platform::{Context, Group, Labels, Route};
use appwrite_core::validators::uid_for;
use appwrite_core::{Error, ErrorType};
use appwrite_core::{ok, params, route};
use serde_json::{Value, json};
use utopia_database::{Document, Value as Field};
use utopia_http::Method;

/// The name the API gives an attribute, and the one the collection stores it under.
const ALIASES: &[(&str, &str)] = &[("tls", "security"), ("authUsername", "httpUser")];

mod inputs;
use appwrite_core::platform::params::{PlatformCustomId, RequiredText};
use inputs::{Description, Events, OptionalText, OptionalToggle, Password, SecretKey, TextKind, Toggle, Url};

struct WebhookId;

impl Parameter for WebhookId {
    fn metadata(&self) -> Value {
        json!({"validator":"UID","default":"","injections":["dbForPlatform"]})
    }
}

impl Input for WebhookId {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let db = context.platform_db()?;
        context.required_str(name, &uid_for(&db))
    }
}

params! { Create {
    webhook_id: param!("webhookId", PlatformCustomId, "Webhook ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    url: param!("url", Url, "Webhook URL."),
    name: param!("name", RequiredText(128), "Webhook name. Max length: 128 chars."),
    events: param!("events", Events, "Events list. Maximum of 100 events are allowed."),
    enabled: param!("enabled", Toggle(true), "Enable or disable a webhook."),
    tls: param!("tls", Toggle(false), "Certificate verification, false for disabled or true for enabled."),
    auth_username: param!("authUsername", Text(255, ""), "Webhook HTTP user. Max length: 255 chars."),
    auth_password: param!("authPassword", Password, "Webhook HTTP password. Max length: 2048 chars."),
    secret: param!("secret", SecretKey, "Webhook secret key. If not provided, a new key will be generated automatically. Key must be at least 8 characters long, and at max 256 characters."),
    description: param!("description", Description, "Optional description for the webhook."),
} }
params! { List {
    queries: param!("queries", AliasedQueries(QueryList(&collections::WEBHOOKS, "Webhooks"), ALIASES), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, url, authUsername, tls, events, enabled, logs, attempts"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }
params! { ById {
    webhook_id: param!("webhookId", WebhookId, "Webhook ID."),
} }
params! { Update {
    webhook_id: param!("webhookId", WebhookId, "Webhook ID."),
    name: param!("name", RequiredText(128), "Webhook name. Max length: 128 chars."),
    url: param!("url", Url, "Webhook URL."),
    events: param!("events", Events, "Events list. Maximum of 100 events are allowed."),
    enabled: param!("enabled", OptionalToggle(true), "Enable or disable a webhook. By default, the current setting is kept."),
    tls: param!("tls", OptionalToggle(false), "Certificate verification, false for disabled or true for enabled. By default, the current setting is kept."),
    auth_username: param!("authUsername", OptionalText(TextKind::Username), "Webhook HTTP user. Max length: 255 chars. By default, the current user is kept."),
    auth_password: param!("authPassword", OptionalText(TextKind::Password), "Webhook HTTP password. Max length: 2048 chars. Omit to keep the current password; it is cleared when the URL changes or TLS verification is disabled."),
    description: param!("description", OptionalText(TextKind::Description), "Optional description for the webhook."),
} }
params! { Secret {
    webhook_id: param!("webhookId", WebhookId, "Webhook ID."),
    secret: param!("secret", SecretKey, "Webhook secret key. If not provided, a new key will be generated automatically. Key must be at least 8 characters long, and at max 256 characters."),
} }

const GROUPS: &[Group] = &[Group::Api, Group::Webhooks];

pub mod create;
pub mod delete;
pub mod get;
pub mod list;
pub mod secret;
pub mod update;

pub(crate) const ROUTES: &[Route] =
    &[create::ROUTE, list::ROUTE, get::ROUTE, delete::ROUTE, update::ROUTE, secret::update::ROUTE];

fn signing_key(secret: Option<String>) -> Result<String> {
    match secret {
        Some(key) => Ok(key),
        None => appwrite_core::auth::proofs::token(128),
    }
}

async fn editable(ctx: &ActionContext<'_>, id: &str) -> Result<Document> {
    let row = Webhook::row(ctx, id).await?;
    if ["httpPass", "signatureKey"].iter().any(|key| matches!(row.get(key), Some(Field::Bool(false)))) {
        return Err(Error::new(ErrorType::GeneralServerError));
    }
    Ok(row)
}

async fn save(ctx: &mut ActionContext<'_>, id: &str, changes: Document) -> Result<Document> {
    let db = ctx.platform_db()?;
    ctx.commit();
    Ok(db.authorization().skip(db.update_document(WEBHOOKS, id, changes)).await?)
}

async fn finish(ctx: &mut ActionContext<'_>, row: Document, secret: Option<String>) -> Result<WebhookModel> {
    let db = ctx.platform_db()?;
    db.authorization().skip(ctx.forget_project(&db)).await?;
    ctx.event_param("webhookId", row.id().to_owned());
    Ok(WebhookModel { webhook: Webhook::from(&row), render: ctx.render(), secret })
}
