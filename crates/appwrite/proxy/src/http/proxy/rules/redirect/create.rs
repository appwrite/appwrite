use super::{RedirectUrl, ResourceType, StatusCode};
use crate::http::proxy::*;

params! { spec CreateRedirect {
    param!("domain", Domain, "Domain name."),
    param!("url", RedirectUrl, "Target URL of redirection"),
    param!("statusCode", StatusCode, "Status code of redirection"),
    param!("resourceId", ProjectUid, "ID of parent resource."),
    param!("resourceType", ResourceType, "Type of parent resource."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/proxy/rules/redirect",
    namespace: "proxy", name: "createRedirectRule", sdk: "createRedirectRule",
    scopes: &["rules.write"], groups: GROUPS, labels: CREATE,
    summary: "Create redirect rule",
    description: "Create a new proxy rule for to redirect from custom domain to another domain.\n\nRule ID is automatically generated as MD5 hash of a rule domain for performance purposes.",
    group: "rules", auth: AUTH, params: CreateRedirect, responses: &[(201, "proxyRule")],
    serve: Php,
);
