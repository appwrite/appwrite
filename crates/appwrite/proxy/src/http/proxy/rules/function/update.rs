use crate::http::proxy::*;

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/proxy/rules/:ruleId/function",
    namespace: "proxy", name: "updateFunctionRule", sdk: "updateFunctionRule",
    scopes: &["rules.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update function rule",
    description: "Update the function and VCS branch a function proxy rule executes. The rule domain cannot be changed.",
    group: "rules", auth: AUTH, params: UpdateFunction, responses: &[(200, "proxyRule")],
    serve: Php,
);
