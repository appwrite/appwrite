use super::super::update_rule;
use super::target;
use crate::http::proxy::{AUTH, Branch, GROUPS};
use crate::model::belongs_to_project;
use appwrite_core::database::documents::{Attributes, is_text};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_database::{Document, Value};
use utopia_http::Method;

params! { Params {
    rule_id: param!("ruleId", ProjectUid, "Rule ID."),
    function_id: param!("functionId", ProjectUid, "ID of function to be executed."),
    branch: param!("branch", Branch, "Name of VCS branch to deploy changes automatically"),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/proxy/rules/:ruleId/function",
    namespace: "proxy", name: "updateFunctionRule", sdk: "updateFunctionRule",
    scopes: &["rules.write"], event: Some("rules.[ruleId].update"),
    audit: Some(Audit { event: "rule.update", resource: "rule/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update function rule",
    description: "Update the function and VCS branch a function proxy rule executes. The rule domain cannot be changed.",
    group: "rules", auth: AUTH, params: Params, responses: &[ok!("proxyRule")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { rule_id, function_id, branch } = params;
    let platform = ctx.platform_db()?;
    let rule = platform.authorization().skip(platform.get_document("rules", &rule_id, Vec::new(), false)).await?;
    if !belongs_to_project(&rule, &ctx.project().sequence)
        || !is_text(&rule, "type", "deployment")
        || !is_text(&rule, "deploymentResourceType", "function")
    {
        return Err(Error::new(ErrorType::RuleNotFound));
    }

    let db = ctx.db()?;
    let function = db.get_document("functions", &function_id, Vec::new(), false).await?;
    if function.is_empty() {
        return Err(Error::new(ErrorType::RuleResourceNotFound));
    }
    let deployment = target(&db, &function, &branch).await?;
    // A serving rule must keep its target when the selected branch has no ready build.
    if !branch.is_empty() && deployment.is_empty() {
        return Err(Error::with_message(
            ErrorType::DeploymentNotFound,
            format!("No ready deployment found for branch: {branch}"),
        ));
    }

    let mut fields = Document::empty();
    fields.put("deploymentId", Value::from(deployment.id()));
    fields.put("deploymentInternalId", Value::from(deployment.sequence_text().as_str()));
    fields.put("deploymentResourceId", Value::from(function.id()));
    fields.put("deploymentResourceInternalId", Value::from(function.sequence_text().as_str()));
    fields.put("deploymentVcsProviderBranch", Value::from(branch.as_str()));
    let search = format!("{} {} {branch}", rule.id(), rule.string_or_empty("domain"));
    fields.put("search", Value::from(search.as_str()));

    update_rule(ctx, &platform, rule.id(), fields).await
}
