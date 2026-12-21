use crate::http::proxy::*;

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/proxy/rules/:ruleId/redirect",
    namespace: "proxy", name: "updateRedirectRule", sdk: "updateRedirectRule",
    scopes: &["rules.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update redirect rule",
    description: "Update the target URL, status code and parent resource of a redirect proxy rule. The rule domain cannot be changed.",
    group: "rules", auth: AUTH, params: UpdateRedirect, responses: &[(200, "proxyRule")],
    serve: Php,
);
