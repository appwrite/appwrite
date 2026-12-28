use super::{AUTH, GROUPS};
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

params! { Params {
    id: param!("projectId", Uid, "Project unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/organization/projects/:projectId",
    namespace: "organization", name: "getOrganizationProject", sdk: "getProject",
    scopes: &["projects.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get organization project",
    description: "Get a project.",
    group: "projects", auth: AUTH, content_type: "", params: Params, responses: &[ok!("project")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    super::get(ctx, &params.id).await
}
