use crate::http::project::inputs::Disabled;
use crate::http::project::stored;
use crate::http::project::*;
use crate::unported::project_format;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::{Error, ErrorType, Result};

params! { Params {
    enabled: param!("enabled", Disabled, "Set whether or not to block free email addresses during signup and email updates."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/deny-free-email",
    namespace: "project", aliases: &["/v1/project/auth/free-emails"],
    name: "updateProjectDenyFreeEmailPolicy", sdk: "updateDenyFreeEmailPolicy",
    scopes: &["policies.write","project.policies.write"],
    event: Some("projects.[projectId].policies.[policy].update"),
    audit: Some(Audit { event: "projects.[projectId].policies.[policy].update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update deny free email policy",
    description: "Configures if emails from free providers such as Gmail or Yahoo are denied during new users sign-ups and email updates.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    if params.enabled && !ctx.plan_allows("supportsFreeEmailValidation") {
        let message = "Your plan does not support free email validation.";
        return Err(Error::with_message(ErrorType::GeneralAccessForbidden, message));
    }

    let project = stored::change_policy(ctx, "deny-free-email", |auths| {
        auths.set("freeEmails".into(), params.enabled.into());
    })
    .await?;

    Ok(ctx.ok(&ctx.project_answer(&project)?))
}
