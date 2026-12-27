use crate::http::proxy::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/proxy/rules/:ruleId",
    namespace: "proxy", name: "deleteRule", sdk: "deleteRule",
    scopes: &["rules.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete rule",
    description: "Delete a proxy rule by its unique ID.",
    group: "rules", auth: AUTH, params: ById, responses: &[(204, "none")],
    serve: Php,
);
