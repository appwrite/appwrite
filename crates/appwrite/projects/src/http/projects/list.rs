use crate::http::projects::GROUPS;
use crate::unported::Unported;
use appwrite_core::database::collections;
use appwrite_core::database::cursor::resolve_cursor;
use appwrite_core::database::documents::query_text;
use appwrite_core::platform::params::{Bool, QueryList, SelectableQueries, Text};
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use serde::Serialize;
use serde_json::{Map, Value};
use utopia_database::Query;
use utopia_http::Method;

params! { Params {
    queries: param!("queries", SelectableQueries(QueryList(&collections::PROJECTS, "Projects"), collections::PROJECTS_SELECTABLE), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, teamId, labels, search, accessedAt"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/projects", namespace: "", name: "listProjects", sdk: "",
    scopes: &["projects.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List projects", description: "", auth: &[],
    params: Params, responses: &[ok!("projectList")],
    serve: Ready(action),
);

#[derive(Serialize)]
struct ProjectList {
    total: i64,
    projects: Vec<Map<String, Value>>,
}

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let team = ctx.team().await?.map(|(_, sequence)| sequence);
    list(ctx, params.queries.into_inner(), &params.search, params.total, team).await
}

pub async fn list(
    ctx: &mut ActionContext<'_>,
    mut queries: Vec<Query>,
    search: &str,
    total: bool,
    team: Option<String>,
) -> Result<Reply> {
    if ctx.render().before(1, 9, 5) {
        return Err(ctx.refuse(Unported::ProjectFormat));
    }
    let db = ctx.platform_db()?;
    if !matches!(search, "" | "0") {
        queries.push(Query::search("search", search));
    }
    if let Some(team) = team {
        queries.push(Query::equal("teamInternalId", [team]));
    }
    resolve_cursor(&db, "projects", &mut queries, "Project").await?;
    let selected: Vec<String> = Query::group_by_type(&queries)?
        .selections
        .iter()
        .flat_map(|query| query.values().values().map(query_text))
        .collect();
    let filter = !selected.is_empty() && !selected.iter().any(|field| field == "*");
    let (rows, total) = ctx.search(&db, "projects", queries, total).await?;
    let mut projects = Vec::with_capacity(rows.len());
    for row in rows {
        let mut project = ctx.project_answer(&row)?;
        if filter {
            project.retain(|field, _| field.starts_with('$') || selected.contains(field));
        }
        projects.push(project);
    }
    Ok(ctx.ok(&ProjectList { total, projects }))
}
