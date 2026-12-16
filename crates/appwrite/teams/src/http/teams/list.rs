//! `GET /v1/teams`: `Modules/Teams/Http/Teams/XList.php`.

use utopia_database::Query;
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::documents::{self, Team};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::params::{Bool, QueryList, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::TeamListModel;
use appwrite_core::{ok, params};

use crate::READ;

params! { Params {
    queries: param!("queries", QueryList(&collections::TEAMS, "Teams"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, total, billingPlan"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/teams",
    name: "listTeams",
    sdk: "list",
    scopes: READ,
    summary: "List teams",
    description: "Get a list of all the teams in which the current user is a member. You can use the parameters to filter your results.",
    group: "teams",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[ok!("teamList")],
    action: action
);

/// `GET /v1/teams`: the teams the caller may read.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let mut queries = params.queries;

    if !params.search.is_empty() {
        queries.push(Query::search("search", &params.search));
    }
    let db = context.db()?;
    queries.resolve_cursor::<Team>(&db, "teams", "Team", |_| true).await?;
    let queries = queries.into_inner();
    let filters = Query::group_by_type(&queries)?.filters;
    let teams: Vec<Team> = documents::find(&db, "teams", queries).await?;
    let total = if params.total { db.count("teams", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    let attributes = context.team_attributes();
    let extensions: Vec<_> = teams.iter().map(|team| context.team_model(team)).collect();
    Ok(context.ok(&TeamListModel { total, teams: &teams, attributes, extensions: &extensions }))
}
