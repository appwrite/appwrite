//! PHP-served Console SDK operations in service order.
use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, Parameter, StaticQueryList};
use appwrite_core::platform::{Group, Labels, Limit, Part, Route};
use appwrite_core::{ok, param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

use crate::http::StaticQueries;

enum Field {
    Template,
    Locale,
    Resource,
    ResourceType,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::Template => json!({
                "validator":"WhiteList", "strict":true, "default":"", "enum":{"name":"ProjectEmailTemplateId"},
                "values":["verification","magicSession","recovery","invitation","mfaChallenge","sessionAlert","otpSession","otpVerification","otpRecovery"]
            }),
            Self::Locale => json!({
                "validator":"LocaleCodes", "injections":["localeCodes"], "default":"", "optional":true,
                "enum":{"name":"ProjectEmailTemplateLocale"}
            }),
            Self::Resource => json!({"validator":"Text","max":256,"default":""}),
            Self::ResourceType => {
                json!({"validator":"WhiteList","strict":false,"values":["rules"],"default":"","enum":{"name":"ConsoleResourceType"}})
            }
        }
    }
}

params! { spec Variables {} }
params! { spec Template {
    param!("templateId", Field::Template, "Email template type. Can be one of: verification, magicSession, recovery, invitation, mfaChallenge, sessionAlert, otpSession, otpVerification, otpRecovery"),
    param!("locale", Field::Locale, "Template locale. If left empty, the fallback locale (en) will be used."),
} }
params! { spec ListOAuth2Providers {
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    param!("queries", StaticQueries("ConsoleOAuth2ProvidersQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: $id"),
} }
params! { spec ListScopes {
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    param!("queries", StaticQueryList(&collections::CONSOLE_SCOPES, "ScopesQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: description, category, deprecated"),
} }
params! { spec Resource {
    param!("value", Field::Resource, "Resource value."),
    param!("type", Field::ResourceType, "Resource type."),
} }

pub mod oauth2_providers;
pub mod resources;
pub mod scopes;
pub mod templates;
pub mod variables;

pub(crate) const ROUTES: &[Route] = &[
    variables::get::ROUTE,
    templates::email::get::ROUTE,
    oauth2_providers::list::ROUTE,
    scopes::project::list::ROUTE,
    scopes::organization::list::ROUTE,
    resources::get::ROUTE,
];
