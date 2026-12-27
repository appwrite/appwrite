use super::store;
use crate::http::project::*;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::{Error, ErrorType, Result};

params! { Params {
    variable_id: param!("variableId", ProjectUid, "Variable unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/project/variables/:variableId",
    namespace: "project",
    name: "deleteProjectVariable", sdk: "deleteVariable",
    scopes: &["project.write"],
    event: Some("variables.[variableId].delete"),
    audit: Some(Audit { event: "project.variable.delete", resource: "project.variable/{request.variableId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Delete project variable",
    description: "Delete a variable by its unique ID. ",
    group: "variables", auth: &["Admin","Key"], content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.db()?;
    let variable = store::find(&db, &params.variable_id).await?;

    ctx.commit();
    if !db.delete_document(store::COLLECTION, variable.id()).await? {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove document from DB"));
    }
    store::mark_outdated(&db).await?;
    ctx.event_param("variableId", variable.id());

    Ok(ctx.no_content())
}
