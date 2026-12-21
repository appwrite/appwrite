use crate::http::proxy::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/proxy/rules/api",
    namespace: "proxy", name: "createAPIRule", sdk: "createAPIRule",
    scopes: &["rules.write"], groups: GROUPS, labels: CREATE,
    summary: "Create API rule",
    description: "Create a new proxy rule for serving Appwrite's API on custom domain.\n\nRule ID is automatically generated as MD5 hash of a rule domain for performance purposes.",
    group: "rules", auth: AUTH, params: CreateApi, responses: &[(201, "proxyRule")],
    serve: Php,
);
