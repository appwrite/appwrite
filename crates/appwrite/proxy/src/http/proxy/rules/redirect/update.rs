use super::super::update_rule;
use super::{RedirectUrl, ResourceType, StatusCode};
use crate::http::proxy::{AUTH, GROUPS};
use crate::model::belongs_to_project;
use appwrite_core::database::documents::{Attributes, is_text};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_database::{Document, Value};
use utopia_http::Method;

params! { Params {
    rule_id: param!("ruleId", ProjectUid, "Rule ID."),
    url: param!("url", RedirectUrl, "Target URL of redirection"),
    status_code: param!("statusCode", StatusCode, "Status code of redirection"),
    resource_id: param!("resourceId", ProjectUid, "ID of parent resource."),
    resource_type: param!("resourceType", ResourceType, "Type of parent resource."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/proxy/rules/:ruleId/redirect",
    namespace: "proxy", name: "updateRedirectRule", sdk: "updateRedirectRule",
    scopes: &["rules.write"], event: Some("rules.[ruleId].update"),
    audit: Some(Audit { event: "rule.update", resource: "rule/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update redirect rule",
    description: "Update the target URL, status code and parent resource of a redirect proxy rule. The rule domain cannot be changed.",
    group: "rules", auth: AUTH, params: Params, responses: &[ok!("proxyRule")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { rule_id, url, status_code, resource_id, resource_type } = params;
    let platform = ctx.platform_db()?;
    let rule = platform.authorization().skip(platform.get_document("rules", &rule_id, Vec::new(), false)).await?;
    if !belongs_to_project(&rule, &ctx.project().sequence) || !is_text(&rule, "type", "redirect") {
        return Err(Error::new(ErrorType::RuleNotFound));
    }
    let collection = match resource_type.as_str() {
        "site" => "sites",
        "function" => "functions",
        _ => {
            return Err(Error::with_message(
                ErrorType::GeneralArgumentInvalid,
                format!("Invalid resource type: {resource_type}"),
            ));
        }
    };
    let resource = ctx.db()?.get_document(collection, &resource_id, Vec::new(), false).await?;
    if resource.is_empty() {
        return Err(Error::new(ErrorType::RuleResourceNotFound));
    }

    let mut fields = Document::empty();
    fields.put("redirectUrl", Value::from(url.as_str()));
    fields.put("redirectStatusCode", Value::Int(status_code));
    fields.put("deploymentResourceType", Value::from(resource_type.as_str()));
    fields.put("deploymentResourceId", Value::from(resource.id()));
    fields.put("deploymentResourceInternalId", Value::from(resource.sequence_text().as_str()));
    update_rule(ctx, &platform, rule.id(), fields).await
}
