use crate::http::projects::GROUPS;
use crate::model::StageList;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_http::Method;

params! { Params {
    project_id: param!("projectId", Uid, "Project unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/projects/:projectId/stages",
    namespace: "projects", name: "listStages", sdk: "listStages",
    scopes: &["stages.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List stages",
    description: "/docs/references/projects/list-stages.md",
    group: "stages", auth: &["Admin"],
    params: Params, responses: &[ok!("stageList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    if !ctx.project().is_console() {
        return Err(Error::new(ErrorType::GeneralAccessForbidden));
    }

    let db = ctx.platform_db()?;

    // Use the caller's permissions for the target project, just like PHP.
    let project = db.get_document("projects", &params.project_id, Vec::new(), false).await?;
    if project.is_empty() {
        return Err(Error::new(ErrorType::ProjectNotFound));
    }
    let onboarding = project.json("onboarding");

    Ok(ctx.ok(&StageList::new(onboarding.as_ref())))
}
