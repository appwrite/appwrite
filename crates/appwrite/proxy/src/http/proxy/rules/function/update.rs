use crate::http::proxy::{AUTH, Branch, GROUPS};
use crate::model::{Rule, belongs_to_project};
use appwrite_core::bus::events::RuleUpdated;
use appwrite_core::database::documents::{Attributes, is_text, resource_internal_id};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_database::{Document, Query, Value};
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
    serve: Ready(action),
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
    let deployment = if branch.is_empty() {
        db.get_document("deployments", &function.string_or_empty("deploymentId"), Vec::new(), false).await?
    } else {
        let queries = vec![
            Query::equal("resourceType", ["functions"]),
            resource_internal_id(&function),
            Query::equal("providerBranch", [branch.as_str()]),
            Query::equal("status", ["ready"]),
            Query::is_not_null("installationId"),
            Query::not_equal("installationId", ""),
            Query::order_desc("$createdAt", None),
            Query::order_desc("$sequence", None),
        ];
        let deployment = db.find_one("deployments", queries).await?;
        // A serving rule must keep its target when the selected branch has no ready build.
        if deployment.is_empty() {
            return Err(Error::with_message(
                ErrorType::DeploymentNotFound,
                format!("No ready deployment found for branch: {branch}"),
            ));
        }
        deployment
    };

    let mut fields = Document::empty();
    fields.put("deploymentId", Value::from(deployment.id()));
    fields.put("deploymentInternalId", Value::from(deployment.sequence_text().as_str()));
    fields.put("deploymentResourceId", Value::from(function.id()));
    fields.put("deploymentResourceInternalId", Value::from(function.sequence_text().as_str()));
    fields.put("deploymentVcsProviderBranch", Value::from(branch.as_str()));
    let search = format!("{} {} {branch}", rule.id(), rule.string_or_empty("domain"));
    fields.put("search", Value::from(search.as_str()));

    ctx.commit();
    let rule = platform.authorization().skip(platform.update_document("rules", rule.id(), fields)).await?;
    ctx.dispatch(&RuleUpdated { rule: rule.clone() }).await;
    ctx.event_param("ruleId", rule.id());
    let model = Rule::read(&rule, &Document::default(), ctx.rule_attributes())?;
    Ok(ctx.ok(&model.render(ctx.render())))
}
