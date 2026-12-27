use crate::http::proxy::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/proxy/rules/function",
    namespace: "proxy", name: "createFunctionRule", sdk: "createFunctionRule",
    scopes: &["rules.write"], groups: GROUPS, labels: CREATE,
    summary: "Create function rule",
    description: "Create a new proxy rule for executing Appwrite Function on custom domain.\n\nRule ID is automatically generated as MD5 hash of a rule domain for performance purposes.",
    group: "rules", auth: AUTH, params: CreateFunction, responses: &[(201, "proxyRule")],
    serve: Php,
);
