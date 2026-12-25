use appwrite_core::Result;
use appwrite_core::database::collections;
use appwrite_core::platform::params::{AliasedQueries, Bool, Input, Parameter, QueryList, Text};
use appwrite_core::platform::{Context, Group, Labels, Route};
use appwrite_core::validators::uid_for;
use appwrite_core::{ok, param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

/// The name the API gives an attribute, and the one the collection stores it under.
const ALIASES: &[(&str, &str)] = &[("tls", "security"), ("authUsername", "httpUser")];

enum Field {
    CustomId,
    Name,
    Url,
    Events,
    Toggle(bool),
    Password,
    Secret,
    Description,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::CustomId => json!({"validator":"CustomId","default":"","injections":["dbForPlatform"]}),
            Self::Name => json!({"validator":"Text","max":128,"default":null}),
            Self::Url => {
                json!({"validator":"PublicURL","schemes":["http","https"],"default":"","example":"https://example.com/webhook"})
            }
            Self::Events => {
                json!({"validator":"Event","arrayMax":100,"default":null,"example":r#"["users.*.create"]"#})
            }
            Self::Toggle(default) => json!({"validator":"Boolean","loose":false,"default":default,"optional":true}),
            Self::Password => json!({"validator":"PasswordFormat","max":2048,"min":1,"optional":true,"default":""}),
            Self::Secret => {
                json!({"validator":"Text","min":8,"max":256,"nullable":true,"optional":true,"default":null})
            }
            Self::Description => json!({"validator":"Text","min":0,"max":1024,"optional":true,"default":""}),
        }
    }
}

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

// Update accepts null to retain the current setting, regardless of its creation default.
struct Nullable<T>(T);
impl<T: Parameter> Parameter for Nullable<T> {
    fn metadata(&self) -> Value {
        let mut field = self.0.metadata();
        field["default"] = Value::Null;
        field["nullable"] = true.into();
        field
    }
}

params! { spec Create {
    param!("webhookId", Field::CustomId, "Webhook ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("url", Field::Url, "Webhook URL."),
    param!("name", Field::Name, "Webhook name. Max length: 128 chars."),
    param!("events", Field::Events, "Events list. Maximum of 100 events are allowed."),
    param!("enabled", Field::Toggle(true), "Enable or disable a webhook."),
    param!("tls", Field::Toggle(false), "Certificate verification, false for disabled or true for enabled."),
    param!("authUsername", Text(255, ""), "Webhook HTTP user. Max length: 255 chars."),
    param!("authPassword", Field::Password, "Webhook HTTP password. Max length: 2048 chars."),
    param!("secret", Field::Secret, "Webhook secret key. If not provided, a new key will be generated automatically. Key must be at least 8 characters long, and at max 256 characters."),
    param!("description", Field::Description, "Optional description for the webhook."),
} }
params! { List {
    queries: param!("queries", AliasedQueries(QueryList(&collections::WEBHOOKS, "Webhooks"), ALIASES), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, url, authUsername, tls, events, enabled, logs, attempts"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }
params! { ById {
    webhook_id: param!("webhookId", WebhookId, "Webhook ID."),
} }
params! { spec Update {
    param!("webhookId", WebhookId, "Webhook ID."),
    param!("name", Field::Name, "Webhook name. Max length: 128 chars."),
    param!("url", Field::Url, "Webhook URL."),
    param!("events", Field::Events, "Events list. Maximum of 100 events are allowed."),
    param!("enabled", Nullable(Field::Toggle(true)), "Enable or disable a webhook. By default, the current setting is kept."),
    param!("tls", Nullable(Field::Toggle(false)), "Certificate verification, false for disabled or true for enabled. By default, the current setting is kept."),
    param!("authUsername", Nullable(Text(255, "")), "Webhook HTTP user. Max length: 255 chars. By default, the current user is kept."),
    param!("authPassword", Nullable(Field::Password), "Webhook HTTP password. Max length: 2048 chars. Omit to keep the current password; it is cleared when the URL changes or TLS verification is disabled."),
    param!("description", Nullable(Field::Description), "Optional description for the webhook."),
} }
params! { spec Secret {
    param!("webhookId", WebhookId, "Webhook ID."),
    param!("secret", Field::Secret, "Webhook secret key. If not provided, a new key will be generated automatically. Key must be at least 8 characters long, and at max 256 characters."),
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
