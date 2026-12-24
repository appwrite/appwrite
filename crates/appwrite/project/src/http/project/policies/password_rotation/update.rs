use crate::http::project::inputs::{OptionalFlag, OptionalSize};
use crate::http::project::stored;
use crate::http::project::*;
use crate::model::Project;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use utopia_database::Value;

params! { Params {
    enabled: param!("enabled", OptionalFlag, "Enable password rotation. Disabled by default."),
    max_age: param!("maxAge", OptionalSize(86_400, 315_360_000), "Maximum password age in seconds. Minimum allowed value is 86400 seconds (1 day), and maximum is 10 years, which is 315360000 seconds. Defaults to 1 year, which is 31536000 seconds."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/password-rotation",
    namespace: "project",
    name: "updatePasswordRotationPolicy", sdk: "updatePasswordRotationPolicy",
    scopes: &["policies.write","project.policies.write"],
    event: Some("projects.[projectId].policies.[policy].update"),
    audit: Some(Audit { event: "projects.[projectId].policies.[policy].update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update password rotation policy",
    description: "Require a password reset when an email/password sign-in uses a password older than the configured maximum age. Options left out keep their current value.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { enabled, max_age } = params;

    let given = [("enabled", enabled.map(Value::from)), ("maxAge", max_age.map(Value::from))];
    let project = stored::change_policy(ctx, "password-rotation", |auths| {
        stored::merge(auths, "passwordRotation", &[("enabled", false.into()), ("maxAge", 31_536_000.into())], &given);
    })
    .await?;

    Ok(ctx.ok(&Project::new(&project, ctx.switches(), ctx.render())))
}
