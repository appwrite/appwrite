use crate::http::proxy::*;

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/proxy/rules/:ruleId/site",
    namespace: "proxy", name: "updateSiteRule", sdk: "updateSiteRule",
    scopes: &["rules.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update site rule",
    description: "Update the site and VCS branch a site proxy rule serves. The rule domain cannot be changed.",
    group: "rules", auth: AUTH, params: UpdateSite, responses: &[(200, "proxyRule")],
    serve: Php,
);
