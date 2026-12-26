//! Proxy rule routes, in service registration order.
use appwrite_core::platform::params::{ClearableText, Input, Parameter, ProjectUid};
use appwrite_core::platform::{Group, Labels, Limit, Part, Route};
use appwrite_core::{param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

enum Field {
    Domain,
    Url,
    StatusCode,
    ResourceType,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::Domain => json!({"validator":"Domain","default":null}),
            Self::Url => json!({"validator":"URL","default":null}),
            Self::StatusCode => json!({
                "validator":"WhiteList","strict":false,"values":[301,302,307,308],"default":null,"enum":{"name":"StatusCode","map":{"301":"MovedPermanently","302":"Found","307":"TemporaryRedirect","308":"PermanentRedirect"}}
            }),
            Self::ResourceType => json!({
                "validator":"WhiteList","strict":false,"values":["site","function"],"default":"","enum":{"name":"ProxyResourceType","map":{"site":"Site","function":"Function"}}
            }),
        }
    }
}

struct Branch;

impl Parameter for Branch {
    fn metadata(&self) -> Value {
        json!({"validator":"Text","max":255,"min":0,"default":"","optional":true})
    }
}

impl Input for Branch {
    type Output = String;

    fn read(&self, context: &mut appwrite_core::platform::Context, name: &str) -> appwrite_core::Result<String> {
        if context.param(name).is_none_or(|value| value.is_null()) {
            return Ok(String::new());
        }
        ClearableText(255).read(context, name)
    }
}

params! { spec CreateApi {
    param!("domain", Field::Domain, "Domain name."),
} }
params! { spec ById {
    param!("ruleId", ProjectUid, "Rule ID."),
} }
// Creation selects the domain. Updates select the existing rule by ID.
macro_rules! rule_params {
    ($create:ident, $update:ident, $($field:expr),+ $(,)?) => {
        params! { spec $create {
            param!("domain", Field::Domain, "Domain name."),
            $($field,)+
        } }
        params! { spec $update {
            param!("ruleId", ProjectUid, "Rule ID."),
            $($field,)+
        } }
    };
}
rule_params!(
    CreateSite,
    UpdateSite,
    param!("siteId", ProjectUid, "ID of site to be executed."),
    param!("branch", Branch, "Name of VCS branch to deploy changes automatically"),
);
params! { spec CreateFunction {
    param!("domain", Field::Domain, "Domain name."),
    param!("functionId", ProjectUid, "ID of function to be executed."),
    param!("branch", Branch, "Name of VCS branch to deploy changes automatically"),
} }
rule_params!(
    CreateRedirect,
    UpdateRedirect,
    param!("url", Field::Url, "Target URL of redirection"),
    param!("statusCode", Field::StatusCode, "Status code of redirection"),
    param!("resourceId", ProjectUid, "ID of parent resource."),
    param!("resourceType", Field::ResourceType, "Type of parent resource."),
);

const CREATE: Labels =
    Labels { abuse: &[Limit::attempts(&[Part::ProjectId, Part::UserId, Part::Url], 10, 60)], ..Labels::NONE };
const GROUPS: &[Group] = &[Group::Api, Group::Proxy];
const AUTH: &[&str] = &["Admin", "Key"];

pub mod rules;

pub(crate) const ROUTES: &[Route] = &[
    rules::api::create::ROUTE,
    rules::site::create::ROUTE,
    rules::function::create::ROUTE,
    rules::redirect::create::ROUTE,
    rules::get::ROUTE,
    rules::list::ROUTE,
    rules::delete::ROUTE,
    rules::status::update::ROUTE,
    rules::site::update::ROUTE,
    rules::function::update::ROUTE,
    rules::redirect::update::ROUTE,
];
