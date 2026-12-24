use crate::http::project::inputs::Size;
use crate::http::project::stored;
use crate::http::project::*;
use crate::model::Project;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    duration: param!("duration", Size(60, 31_536_000), "Maximum session length in seconds. Minium allowed value is 60 seconds, and maximum is 1 year, which is 31536000 seconds."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/session-duration",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/duration"],
    name: "updateProjectSessionDurationPolicy", sdk: "updateSessionDurationPolicy",
    scopes: &["policies.write","project.policies.write"],
    event: Some("projects.[projectId].policies.[policy].update"),
    audit: Some(Audit { event: "projects.[projectId].policies.[policy].update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update session duration policy",
    description: "Update maximum duration how long sessions created within a project should stay active for.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let project = stored::change_policy(ctx, "session-duration", |auths| {
        auths.set("duration".into(), params.duration.into());
    })
    .await?;

    Ok(ctx.ok(&Project::new(&project, ctx.switches(), ctx.render())))
}
