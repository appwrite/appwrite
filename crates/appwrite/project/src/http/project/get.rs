use crate::http::project::*;
use crate::model::Project;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Reply};

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project",
    namespace: "project", aliases: &["/v1/projects/:projectId"],
    name: "getProject", sdk: "get",
    scopes: &["project.read"], groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Get project",
    description: "Get a project.",
    auth: &["Admin","Key"], content_type: "",
    params: Empty, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>) -> Result<Reply> {
    let project = Project::new(&ctx.project().document, ctx.switches(), ctx.render());

    Ok(ctx.ok(&project))
}
