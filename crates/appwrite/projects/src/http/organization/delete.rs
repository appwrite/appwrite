use super::{AUTH, GROUPS};
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Result, params, route};
use utopia_http::Method;

params! { Params {
    id: param!("projectId", Uid, "Project unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/organization/projects/:projectId",
    namespace: "organization", name: "deleteOrganizationProject", sdk: "deleteProject",
    scopes: &["projects.write"], audit: Some(Audit { event: "projects.delete", resource: "project/{request.projectId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Delete organization project",
    description: "Delete a project by its unique ID.",
    group: "projects", auth: AUTH, content_type: "", params: Params, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    super::delete(ctx, &params.id).await
}
