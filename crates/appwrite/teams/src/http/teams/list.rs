//! `GET /v1/teams`: `Modules/Teams/Http/Teams/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::database::cursor::resolve_cursor;
use appwrite_core::database::documents::{self, Team};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::TeamListModel;

use crate::READ;

pub const ROUTE: Route = route!(
    GET "/v1/teams",
    name: "listTeams",
    sdk: "list",
    scopes: READ,
    action: action
);

/// `GET /v1/teams`: the teams the caller may read.
pub async fn action(context: &mut Context) -> Result<Response> {
    let mut queries = context.queries(&collections::TEAMS)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;

    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }
    let db = context.db()?;
    resolve_cursor(&db, "teams", &mut queries, "Team").await?;
    let filters = Query::group_by_type(&queries)?.filters;
    let teams: Vec<Team> = documents::all(&db.find("teams", queries, PermissionType::Read).await?);
    let total = if include_total { db.count("teams", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    let attributes = context.state.hooks.team_attributes(context);
    let extensions: Vec<_> = teams.iter().map(|team| context.state.hooks.team_model(context, team)).collect();
    Ok(context.ok(&TeamListModel { total, teams: &teams, attributes, extensions: &extensions }))
}
