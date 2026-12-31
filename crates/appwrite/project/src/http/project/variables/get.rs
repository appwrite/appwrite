use super::store;
use crate::http::project::*;
use crate::model::Variable;
use appwrite_core::Result;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Reply};

params! { Params {
    variable_id: param!("variableId", ProjectUid, "Variable unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/variables/:variableId",
    namespace: "project",
    name: "getProjectVariable", sdk: "getVariable",
    scopes: &["project.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get project variable",
    description: "Get a variable by its unique ID. ",
    group: "variables", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("variable")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { variable_id } = params;

    let db = ctx.db()?;

    let variable = store::find(&db, &variable_id).await?;

    Ok(ctx.ok(&Variable::new(&variable, ctx.render())))
}
