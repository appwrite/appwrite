//! `GET /v1/teams/:teamId`: `Modules/Teams/Http/Teams/Get.php`.

use utopia_http::Response;

use appwrite_core::database::documents::{self, Team};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::TeamModel;
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::READ;

pub const ROUTE: Route = route!(
    GET "/v1/teams/:teamId",
    name: "getTeam",
    sdk: "get",
    scopes: READ,
    action: action
);

/// `GET /v1/teams/:teamId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let team_id = context.required_str("teamId", &uid())?;
    let team = team_or_404(context, &team_id).await?;
    let attributes = context.state.hooks.team_attributes(context);
    let extension = context.state.hooks.team_model(context, &team);
    Ok(context.ok(&TeamModel { team: &team, attributes, extension: extension.as_deref() }))
}

/// `$dbForProject->getDocument('teams', $teamId)`, or `team_not_found`: a
/// team the caller may not read is not found either.
pub(crate) async fn team_or_404(context: &mut Context, id: &str) -> Result<Team> {
    let db = context.db()?;
    documents::get::<Team>(&db, "teams", id).await?.ok_or_else(|| Error::new(ErrorType::TeamNotFound))
}
