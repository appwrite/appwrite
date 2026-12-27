use crate::http::project::inputs::Disabled;
use crate::http::project::stored;
use crate::http::project::*;
use crate::unported::project_format;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::{Error, ErrorType, Result};

params! { Params {
    enabled: param!("enabled", Disabled, "Set whether or not to block disposable email addresses during signup and email updates."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/deny-disposable-email",
    namespace: "project", aliases: &["/v1/project/auth/disposable-emails"],
    name: "updateProjectDenyDisposableEmailPolicy", sdk: "updateDenyDisposableEmailPolicy",
    scopes: &["policies.write","project.policies.write"],
    event: Some("projects.[projectId].policies.[policy].update"),
    audit: Some(Audit { event: "projects.[projectId].policies.[policy].update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update deny disposable email policy",
    description: "Configures if disposable emails from known temporary domains are denied during new users sign-ups and email updates.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    if params.enabled && !ctx.plan_allows("supportsDisposableEmailValidation") {
        let message = "Your plan does not support disposable email validation.";
        return Err(Error::with_message(ErrorType::GeneralAccessForbidden, message));
    }

    let project = stored::change_policy(ctx, "deny-disposable-email", |auths| {
        auths.set("disposableEmails".into(), params.enabled.into());
    })
    .await?;

    Ok(ctx.ok(&ctx.project_answer(&project)?))
}
