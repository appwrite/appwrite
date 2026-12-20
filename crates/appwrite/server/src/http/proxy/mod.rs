//! PHP-served proxy rule SDK declarations, in service registration order.
use appwrite_core::platform::params::{Bool, Parameter, ProjectUid};
use appwrite_core::platform::{Group, Labels, Limit, Part, Route};
use appwrite_core::{param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

enum Field {
    Domain,
    Branch,
    Url,
    StatusCode,
    ResourceType,
    Queries,
    Search,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::Domain => json!({"validator":"Domain","default":null}),
            Self::Branch => json!({"validator":"Text","max":255,"min":0,"default":"","optional":true}),
            Self::Url => json!({"validator":"URL","default":null}),
            Self::StatusCode => json!({
                "validator":"WhiteList","strict":false,"values":[301,302,307,308],"default":null,"enum":{"name":"StatusCode","map":{"301":"MovedPermanently","302":"Found","307":"TemporaryRedirect","308":"PermanentRedirect"}}
            }),
            Self::ResourceType => json!({
                "validator":"WhiteList","strict":false,"values":["site","function"],"default":"","enum":{"name":"ProxyResourceType","map":{"site":"Site","function":"Function"}}
            }),
            Self::Queries => json!({"validator":"Rules","default":[],"optional":true}),
            Self::Search => json!({"validator":"Text","max":256,"default":"","optional":true,"deprecated":true}),
        }
    }
}

params! { spec CreateApi {
    param!("domain", Field::Domain, "Domain name."),
} }
params! { spec ById {
    param!("ruleId", ProjectUid, "Rule ID."),
} }
params! { spec List {
    param!("queries", Field::Queries, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/databases#querying-documents). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: domain, type, trigger, deploymentResourceType, deploymentResourceId, deploymentId, deploymentVcsProviderBranch"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    param!("search", Field::Search, "Search term to filter your list results. Max length: 256 chars."),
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
    param!("branch", Field::Branch, "Name of VCS branch to deploy changes automatically"),
);
rule_params!(
    CreateFunction,
    UpdateFunction,
    param!("functionId", ProjectUid, "ID of function to be executed."),
    param!("branch", Field::Branch, "Name of VCS branch to deploy changes automatically"),
);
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
