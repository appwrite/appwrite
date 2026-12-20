use crate::http::proxy::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/proxy/rules",
    namespace: "proxy", name: "listRules", sdk: "listRules",
    scopes: &["rules.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List rules",
    description: "Get a list of all the proxy rules. You can use the query params to filter your results.",
    group: "rules", auth: AUTH, params: List, responses: &[(200, "proxyRuleList")],
    serve: Php,
);
