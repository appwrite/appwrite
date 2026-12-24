use crate::http::project::inputs::Size;
use crate::http::project::stored;
use crate::http::project::*;
use crate::model::Project;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    total: param!("total", Size(1, 100), "Set the maximum number of sessions allowed per user. Value can be between 1 and 100."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/session-limit",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/max-sessions"],
    name: "updateProjectSessionLimitPolicy", sdk: "updateSessionLimitPolicy",
    scopes: &["policies.write","project.policies.write"],
    event: Some("projects.[projectId].policies.[policy].update"),
    audit: Some(Audit { event: "projects.[projectId].policies.[policy].update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update session limit policy",
    description: "Update the maximum number of sessions allowed per user. When the limit is hit, the oldest session will be deleted to make room for new one.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let project = stored::change_policy(ctx, "session-limit", |auths| {
        auths.set("maxSessions".into(), params.total.into());
    })
    .await?;

    Ok(ctx.ok(&Project::new(&project, ctx.switches(), ctx.render())))
}
