use crate::http::project::inputs::OptionalFlag;
use crate::http::project::stored;
use crate::http::project::*;
use crate::model::Project;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use utopia_database::Value;

params! { Params {
    totp: param!("totp", OptionalFlag, "Set to true to allow TOTP to complete an MFA challenge, or false to disable it."),
    email: param!("email", OptionalFlag, "Set to true to allow email to complete an MFA challenge, or false to disable it."),
    phone: param!("phone", OptionalFlag, "Set to true to allow phone (SMS) to complete an MFA challenge, or false to disable it."),
    custom: param!("custom", OptionalFlag, "Set to true to allow the custom factor to complete an MFA challenge, or false to disable it."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/mfa-factors",
    namespace: "project",
    name: "updateProjectMFAFactorsPolicy", sdk: "updateMFAFactorsPolicy",
    scopes: &["policies.write","project.policies.write"],
    event: Some("projects.[projectId].policies.[policy].update"),
    audit: Some(Audit { event: "projects.[projectId].policies.[policy].update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update MFA factors policy",
    description: "Updating this policy allows you to control which factors users can use to complete an MFA challenge. Disabled factors cannot be used to create a challenge and are reported as unavailable when listing factors. The custom factor is disabled by default; enable it to deliver challenge codes through your own channel. Recovery codes always remain available as a fallback.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { totp, email, phone, custom } = params;

    let given = [
        ("totp", totp.map(Value::from)),
        ("email", email.map(Value::from)),
        ("phone", phone.map(Value::from)),
        ("custom", custom.map(Value::from)),
    ];
    let project = stored::change_policy(ctx, "mfa-factors", |auths| {
        stored::merge(auths, "mfaFactors", &[], &given);
    })
    .await?;

    Ok(ctx.ok(&Project::new(&project, ctx.switches(), ctx.render())))
}
