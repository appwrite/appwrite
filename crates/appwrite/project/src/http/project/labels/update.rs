use crate::http::project::inputs::Labels as ProjectLabels;
use crate::http::project::*;
use crate::model::Project;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::database::documents;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use utopia_database::Document;

params! { Params {
    labels: param!("labels", ProjectLabels, "Array of project labels. Replaces the previous labels. Maximum of 1000 labels are allowed, each up to 36 alphanumeric characters long."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/labels",
    namespace: "project", aliases: &["/v1/projects/:projectId/labels"],
    name: "updateProjectLabels", sdk: "updateLabels",
    scopes: &["project.write"],
    audit: Some(Audit { event: "project.labels.update", resource: "project.labels/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update project labels",
    description: "Update the project labels. Labels can be used to easily filter projects in an organization.",
    auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let mut updates = Document::default();
    updates.put("labels", documents::strings(&params.labels));
    let project = ctx.update_project(updates).await?;

    Ok(ctx.ok(&Project::new(&project, ctx.switches(), ctx.render())))
}
