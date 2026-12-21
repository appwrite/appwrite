//! Console SDK operations in service order.
use appwrite_core::platform::params::Parameter;
use appwrite_core::platform::{Group, Labels, Limit, Part, Route};
use appwrite_core::{ok, param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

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

params! { spec Template {
    param!("templateId", Field::Template, "Email template type. Can be one of: verification, magicSession, recovery, invitation, mfaChallenge, sessionAlert, otpSession, otpVerification, otpRecovery"),
    param!("locale", Field::Locale, "Template locale. If left empty, the fallback locale (en) will be used."),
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
