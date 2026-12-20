use crate::http::proxy::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/proxy/rules/:ruleId",
    namespace: "proxy", name: "getRule", sdk: "getRule",
    scopes: &["rules.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get rule",
    description: "Get a proxy rule by its unique ID.",
    group: "rules", auth: AUTH, params: ById, responses: &[(200, "proxyRule")],
    serve: Php,
);
