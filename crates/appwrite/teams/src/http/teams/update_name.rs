use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::TeamModel;
use appwrite_core::{Result, ok, params};

use crate::http::teams::get::team_or_404;
use crate::http::write::{TeamName, update_team};
use crate::{UPDATE_AUDIT, WRITE};

params! { Params {
    team_id: param!("teamId", Uid, "Team ID."),
    name: param!("name", TeamName, "New team name. Max length: 128 chars."),
} }

pub const ROUTE: Route = route!(
    PUT "/v1/teams/:teamId",
    name: "updateTeamName",
    sdk: "updateName",
    scopes: WRITE,
    summary: "Update name",
    description: "Update the team's name by its unique ID.",
    group: "teams",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[ok!("team")],
    event: "teams.[teamId].update",
    audit: UPDATE_AUDIT,
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    update_name(context, &params.team_id, &params.name).await
}

pub async fn update_name(context: &mut ActionContext<'_>, team_id: &str, name: &str) -> Result<Response> {
    let team = team_or_404(context, team_id).await?;

    let mut changes = Document::default();
    changes.put("name", Value::from(name));
    changes.put("search", Value::from(format!("{team_id} {name}").as_str()));

    let team = update_team(context, &team.id, changes).await?;

    let attributes = context.team_attributes();
    let extension = context.team_model(&team);
    Ok(context.ok(&TeamModel { team: &team, attributes, extension: extension.as_deref() }))
}
