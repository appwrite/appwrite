use crate::http::proxy::*;

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/proxy/rules/:ruleId/status",
    namespace: "proxy", aliases: &["/v1/proxy/rules/:ruleId/verification"], name: "updateRuleVerification", sdk: "updateRuleStatus",
    scopes: &["rules.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update rule status",
    description: "If not succeeded yet, retry verification process of a proxy rule domain. This endpoint triggers domain verification by checking DNS records. If verification is successful, a TLS certificate will be automatically provisioned for the domain asynchronously in the background. A verified rule whose certificate renewal failed or is blocked, or whose certificate expired, is checked the same way, and its certificate renewed in the background.\n\nA domain may also be assigned to a project with a TXT record at `_appwrite.<domain>` holding the project ID. The record is optional until another project tries to add the domain: from then on, an unverified rule verifies only once the record holds this project's ID, as listed in the rule's records. A domain assigned to another project never verifies here, and publishing the record lets this project claim a domain another one holds.",
    group: "rules", auth: AUTH, params: ById, responses: &[(200, "proxyRule")],
    serve: Php,
);
