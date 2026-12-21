use crate::http::proxy::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/proxy/rules/site",
    namespace: "proxy", name: "createSiteRule", sdk: "createSiteRule",
    scopes: &["rules.write"], groups: GROUPS, labels: CREATE,
    summary: "Create site rule",
    description: "Create a new proxy rule for serving Appwrite Site on custom domain.\n\nRule ID is automatically generated as MD5 hash of a rule domain for performance purposes.",
    group: "rules", auth: AUTH, params: CreateSite, responses: &[(201, "proxyRule")],
    serve: Php,
);
