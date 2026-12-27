use crate::http::proxy::{AUTH, GROUPS};
use crate::model::belongs_to_project;
use appwrite_core::bus::events::RuleDeleted;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params, route};
use utopia_http::Method;

params! { Params {
    rule_id: param!("ruleId", ProjectUid, "Rule ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/proxy/rules/:ruleId",
    namespace: "proxy", name: "deleteRule", sdk: "deleteRule",
    scopes: &["rules.write"], event: Some("rules.[ruleId].delete"),
    audit: Some(Audit { event: "rule.delete", resource: "rule/{request.ruleId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Delete rule",
    description: "Delete a proxy rule by its unique ID.",
    group: "rules", auth: AUTH, content_type: "", params: Params, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let platform = ctx.platform_db()?;
    let authorization = platform.authorization();
    let rule = authorization.skip(platform.get_document("rules", &params.rule_id, Vec::new(), false)).await?;
    if !belongs_to_project(&rule, &ctx.project().sequence) {
        return Err(Error::new(ErrorType::RuleNotFound));
    }
    ctx.commit();
    authorization.skip(platform.delete_document("rules", rule.id())).await?;
    ctx.dispatch(&RuleDeleted { rule: rule.clone() }).await;
    ctx.enqueue_delete_required("document", php_std::Value::Array(rule.plain_copy()).to_json()).await?;
    ctx.event_param("ruleId", rule.id());
    Ok(ctx.no_content())
}
