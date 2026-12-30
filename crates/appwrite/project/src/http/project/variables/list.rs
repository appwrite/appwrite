use super::store;
use crate::http::project::*;
use crate::model::{Variable, VariableList, VariableRow};
use appwrite_core::Result;
use appwrite_core::database::collections;
use appwrite_core::platform::params::QueryList;
use appwrite_core::platform::{ActionContext, Reply};
use utopia_database::Query;

params! { Params {
    queries: param!("queries", QueryList(&collections::VARIABLES, "Variables"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: key, resourceType, resourceId, secret"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/variables",
    namespace: "project",
    name: "listProjectVariables", sdk: "listVariables",
    scopes: &["project.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List project variables",
    description: "Get a list of all project environment variables.",
    group: "variables", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("variableList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        mut queries,
        total,
    } = params;

    let db = ctx.db()?;
    queries.push(Query::equal("resourceType", ["project"]));
    queries.resolve_cursor::<VariableRow>(&db, store::COLLECTION, "Variable", VariableRow::is_of_project).await?;

    let (rows, total) = ctx.search_page::<VariableRow>(&db, store::COLLECTION, queries, total).await?;
    let render = ctx.render();
    let variables = rows.iter().map(|row| Variable::new(&row.0, render)).collect();

    Ok(ctx.ok(&VariableList { total, variables }))
}
