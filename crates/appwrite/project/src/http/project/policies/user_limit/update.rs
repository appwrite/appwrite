use crate::http::project::inputs::NullableSize;
use crate::http::project::stored;
use crate::http::project::*;
use crate::model::Project;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    total: param!("total", NullableSize(0, 10_000), "Set the maximum number of users allowed in the project. Value can be between 0 and 10000. Use 0 or null to disable the limit."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/user-limit",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/limit"],
    name: "updateProjectUserLimitPolicy", sdk: "updateUserLimitPolicy",
    scopes: &["policies.write","project.policies.write"],
    event: Some("projects.[projectId].policies.[policy].update"),
    audit: Some(Audit { event: "projects.[projectId].policies.[policy].update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update user limit policy",
    description: "Update the maximum number of users in the project. When the limit is hit or amount of existing users already exceeded the limit, all users remain active, but new user sign up will be prohibited.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let project = stored::change_policy(ctx, "user-limit", |auths| {
        auths.set("limit".into(), params.total.unwrap_or_default().into());
    })
    .await?;

    Ok(ctx.ok(&Project::new(&project, ctx.switches(), ctx.render())))
}
