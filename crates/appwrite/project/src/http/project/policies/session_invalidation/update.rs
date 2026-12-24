use crate::http::project::inputs::Enabled;
use crate::http::project::stored;
use crate::http::project::*;
use crate::model::Project;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    enabled: param!("enabled", Enabled, "Toggle session invalidation policy. Set to true if you want password change to invalidate all sessions of an user, or false to keep sessions active."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/session-invalidation",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/session-invalidation"],
    name: "updateProjectSessionInvalidationPolicy", sdk: "updateSessionInvalidationPolicy",
    scopes: &["policies.write","project.policies.write"],
    event: Some("projects.[projectId].policies.[policy].update"),
    audit: Some(Audit { event: "projects.[projectId].policies.[policy].update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update session invalidation policy",
    description: "Updating this policy allows you to control if existing sessions should be invalidated when a password of a user is changed. When enabled, and user changes their password, they will be logged out of all their devices.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let project = stored::change_policy(ctx, "session-invalidation", |auths| {
        auths.set("invalidateSessions".into(), params.enabled.into());
    })
    .await?;

    Ok(ctx.ok(&Project::new(&project, ctx.switches(), ctx.render())))
}
