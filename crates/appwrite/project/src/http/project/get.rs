use crate::http::project::*;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Reply};

params! { Params {} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project",
    namespace: "project", aliases: &["/v1/projects/:projectId"],
    name: "getProject", sdk: "get",
    scopes: &["project.read"], groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Get project",
    description: "Get a project.",
    auth: &["Admin","Key"], content_type: "",
    params: Params, responses: &[ok!("project")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, _: Params) -> Result<Reply> {
    let project = ctx.project_answer(&ctx.project().document)?;

    Ok(ctx.ok(&project))
}
