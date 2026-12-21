//! PHP-served organization SDK operations in service order.
use appwrite_core::platform::params::{Bool, Parameter, RequiredText, Text, Uid};
use appwrite_core::platform::{Group, Labels, Limit, Part, Route};
use appwrite_core::{ok, param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

use crate::http::StaticQueries;

enum Field {
    ProjectId,
    Region,
    Name,
    KeyId,
    CustomKeyId,
    Scopes,
    Duration,
    Expiry { future: bool },
    Description { nullable: bool },
    OptionalId,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::ProjectId => json!({"validator":"ProjectId","default":""}),
            // Resolve deployment-specific choices in the renderer.
            Self::Region => json!({"validator":"Region","enum":{"name":"Region"},"default":"default","optional":true}),
            Self::Name => json!({"validator":"Text","max":128,"default":null}),
            Self::KeyId => json!({"validator":"UID","default":"","injections":["dbForPlatform"]}),
            Self::CustomKeyId => json!({"validator":"CustomId","default":"","injections":["dbForPlatform"]}),
            Self::Scopes => json!({
                "validator":"ProjectScopes","strict":true,"arrayMax":200,"enum":{"name":"ProjectKeyScopes"},
                "default":[],"example":r#"["users.read"]"#
            }),
            Self::Duration => json!({"validator":"Range","min":1,"max":3600,"default":null,"example":600}),
            Self::Expiry { future } => {
                json!({"validator":"Datetime","nullable":true,"optional":true,"future":future,"default":null})
            }
            Self::Description { nullable } => json!({
                "validator":"Text","max":1024,"min":0,"optional":true,"nullable":nullable,
                "default":if *nullable { Value::Null } else { Value::from("") }
            }),
            Self::OptionalId => json!({"validator":"UID","default":"","optional":true}),
        }
    }
}

params! { spec CreateProject {
    param!("projectId", Field::ProjectId, "Unique Id. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, and hyphen. Can't start with a special char. Max length is 36 chars."),
    param!("name", Field::Name, "Project name. Max length: 128 chars."),
    param!("region", Field::Region, "Project Region."),
} }

params! { spec ListProjects {
    param!("queries", StaticQueries("Projects"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, teamId, labels, search, accessedAt"),
    param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

params! { spec Project {
    param!("projectId", Uid, "Project unique ID."),
} }

params! { spec UpdateProject {
    param!("projectId", Uid, "Project unique ID."),
    param!("name", Field::Name, "Project name. Max length: 128 chars."),
} }

params! { spec CreateKey {
    param!("projectId", Uid, "Project unique ID."),
    param!("keyId", Field::CustomKeyId, "Key ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Field::Name, "Key name. Max length: 128 chars."),
    param!("scopes", Field::Scopes, "Key scopes list. Maximum of 200 scopes are allowed."),
    param!("expire", Field::Expiry { future: false }, "Expiration time in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. Use null for unlimited expiration."),
    param!("description", Field::Description { nullable: false }, "Optional description for the key."),
} }

params! { spec EphemeralKey {
    param!("projectId", Uid, "Project unique ID."),
    param!("scopes", Field::Scopes, "Key scopes list. Maximum of 200 scopes are allowed."),
    param!("duration", Field::Duration, "Time in seconds before ephemeral key expires. Maximum duration is 3600 seconds."),
} }

params! { spec ListKeys {
    param!("projectId", Uid, "Project unique ID."),
    param!("queries", StaticQueries("Keys"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: expire, accessedAt, name, scopes"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

params! { spec Key {
    param!("projectId", Uid, "Project unique ID."),
    param!("keyId", Field::KeyId, "Key ID."),
} }

params! { spec UpdateKey {
    param!("projectId", Uid, "Project unique ID."),
    param!("keyId", Field::KeyId, "Key ID."),
    param!("name", Field::Name, "Key name. Max length: 128 chars."),
    param!("scopes", Field::Scopes, "Key scopes list. Maximum of 200 scopes are allowed."),
    param!("expire", Field::Expiry { future: false }, "Expiration time in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. Use null for unlimited expiration."),
    param!("description", Field::Description { nullable: true }, "Optional description for the key."),
} }

params! { spec CreateTransfer {
    param!("projectId", Uid, "ID of the project to transfer."),
    param!("recipientId", Field::OptionalId, "ID of the only organization allowed to claim the project. Leave empty to allow any organization."),
    param!("expire", Field::Expiry { future: true }, "Expiration time in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. Defaults to 24 hours from now. Maximum of 30 days from now."),
} }

params! { spec ListTransfers {
    param!("projectId", Field::OptionalId, "Only list the transfers of this project."),
    param!("queries", StaticQueries("Transfers"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: recipientId, expire"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

params! { spec GetTransfer {
    param!("transferId", Uid, "Transfer ID."),
    param!("secret", Text(256, ""), "Transfer secret. Required unless the project belongs to your organization."),
} }

params! { spec DeleteTransfer {
    param!("transferId", Uid, "Transfer ID."),
} }

params! { spec ClaimTransfer {
    param!("transferId", Uid, "Transfer ID."),
    param!("secret", RequiredText(256), "Transfer secret."),
    param!("name", Text(128, ""), "New project name. Leave empty to keep the current name."),
} }

const GROUPS: &[Group] = &[Group::Api, Group::Organization];
const AUTH: &[&str] = &["Admin", "Key", "Organization"];
const ORG_AUTH: &[&str] = &["Admin", "Organization"];
const TRANSFER_LIMIT: Labels = Labels { abuse: &[Limit::attempts(&[Part::Ip, Part::Url], 10, 3600)], ..Labels::NONE };

pub mod projects;
pub mod transfers;

pub(crate) const ROUTES: &[Route] = &[
    projects::create::ROUTE,
    projects::list::ROUTE,
    projects::get::ROUTE,
    projects::update::ROUTE,
    projects::delete::ROUTE,
    projects::keys::create::ROUTE,
    projects::keys::ephemeral::create::ROUTE,
    projects::keys::list::ROUTE,
    projects::keys::get::ROUTE,
    projects::keys::update::ROUTE,
    projects::keys::delete::ROUTE,
    transfers::create::ROUTE,
    transfers::list::ROUTE,
    transfers::get::ROUTE,
    transfers::delete::ROUTE,
    transfers::status::update::ROUTE,
];
