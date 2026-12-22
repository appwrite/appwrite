//! PHP-served webhook SDK declarations in service order.
use appwrite_core::platform::params::{Bool, Parameter, Text};
use appwrite_core::platform::{Group, Labels, Route};
use appwrite_core::{ok, param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

use crate::http::StaticQueries;

enum Field {
    Id,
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
            Self::Id => json!({"validator":"UID","default":"","injections":["dbForPlatform"]}),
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
params! { spec List {
    param!("queries", StaticQueries("Webhooks"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, url, authUsername, tls, events, enabled, logs, attempts"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }
params! { spec ById {
    param!("webhookId", Field::Id, "Webhook ID."),
} }
params! { spec Update {
    param!("webhookId", Field::Id, "Webhook ID."),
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
    param!("webhookId", Field::Id, "Webhook ID."),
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
