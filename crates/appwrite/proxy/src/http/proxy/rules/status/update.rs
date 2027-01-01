use crate::http::proxy::{AUTH, GROUPS};
use crate::model::{Rule, belongs_to_project};
use appwrite_core::database::documents::{Attributes, is_text};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::unported::Reason;
use appwrite_core::{Error, ErrorType, Result, params, route};
use utopia_database::Document;
use utopia_database::datetime::Timestamp;
use utopia_http::Method;

params! { Params {
    rule_id: param!("ruleId", ProjectUid, "Rule ID."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/proxy/rules/:ruleId/status",
    namespace: "proxy", aliases: &["/v1/proxy/rules/:ruleId/verification"], name: "updateRuleVerification", sdk: "updateRuleStatus",
    scopes: &["rules.write"], event: Some("rules.[ruleId].update"),
    audit: Some(Audit { event: "rule.update", resource: "rule/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update rule status",
    description: "If not succeeded yet, retry verification process of a proxy rule domain. This endpoint triggers domain verification by checking DNS records. If verification is successful, a TLS certificate will be automatically provisioned for the domain asynchronously in the background. A verified rule whose certificate renewal failed or is blocked, or whose certificate expired, is checked the same way, and its certificate renewed in the background.\n\nA domain may also be assigned to a project with a TXT record at `_appwrite.<domain>` holding the project ID. The record is optional until another project tries to add the domain: from then on, an unverified rule verifies only once the record holds this project's ID, as listed in the rule's records. A domain assigned to another project never verifies here, and publishing the record lets this project claim a domain another one holds.",
    group: "rules", auth: AUTH, params: Params, responses: &[(200, "proxyRule")],
    serve: Rust(action),
);

#[derive(Clone, Copy)]
struct Verification;

impl Reason for Verification {
    fn name(self) -> &'static str {
        "ruleVerification"
    }

    fn message(self) -> &'static str {
        "PHP handles domain verification and certificate renewal."
    }
}

fn needs_renewal(certificate: &Document) -> bool {
    if is_text(certificate, "status", "failed") || is_text(certificate, "status", "blocked") {
        return true;
    }
    match certificate.string("expireDate").as_deref() {
        None => certificate.is_set("expireDate"),
        Some("" | "0") => false,
        Some(date) => Timestamp::parse(date).is_none_or(|expiry| expiry.unix() <= Timestamp::now().unix()),
    }
}

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let platform = ctx.platform_db()?;
    let rule =
        platform.authorization().skip(platform.get_document("rules", &params.rule_id, Vec::new(), false)).await?;
    if !belongs_to_project(&rule, &ctx.project().sequence) {
        return Err(Error::new(ErrorType::RuleNotFound));
    }
    let mut certificate = Rule::certificate(&platform, &rule).await?;
    // Only the early return in PHP's Status/Update. Leave all writes and queue decisions to PHP.
    // Cloud verifies an SMTP rule on a path of its own, whatever its status.
    let settled =
        is_text(&rule, "status", "verifying") || is_text(&rule, "status", "verified") && !needs_renewal(&certificate);
    if is_text(&rule, "protocol", "smtp") || !settled {
        return Err(ctx.refuse(Verification));
    }

    ctx.event_param("ruleId", rule.id());
    // Unlike GET, the status response keeps the rule's own logs.
    certificate.remove("logs");
    let model = Rule::read(&rule, &certificate, ctx.rule_attributes())?;
    Ok(ctx.ok(&model.render(ctx.render())))
}
