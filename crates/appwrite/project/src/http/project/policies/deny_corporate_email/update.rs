use crate::http::project::inputs::Disabled;
use crate::http::project::stored;
use crate::http::project::*;
use crate::unported::project_format;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::{Error, ErrorType, Result};

params! { Params {
    enabled: param!("enabled", Disabled, "Set whether or not to restrict sign-ups and email updates to corporate email addresses only."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/deny-corporate-email",
    namespace: "project", aliases: &["/v1/project/auth/corporate-emails"],
    name: "updateProjectDenyCorporateEmailPolicy", sdk: "updateDenyCorporateEmailPolicy",
    scopes: &["policies.write","project.policies.write"],
    event: Some("projects.[projectId].policies.[policy].update"),
    audit: Some(Audit { event: "projects.[projectId].policies.[policy].update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update deny non-corporate email policy",
    description: "Configures if only corporate email addresses (non-free and non-disposable domains) are allowed during new user sign-ups and email updates.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    if params.enabled && !ctx.plan_allows("supportsCorporateEmailValidation") {
        let message = "Your plan does not support corporate email validation.";
        return Err(Error::with_message(ErrorType::GeneralAccessForbidden, message));
    }

    let project = stored::change_policy(ctx, "deny-corporate-email", |auths| {
        auths.set("corporateEmails".into(), params.enabled.into());
    })
    .await?;

    Ok(ctx.ok(&ctx.project_answer(&project)?))
}
