//! `GET /v1/teams/:teamId`: `Modules/Teams/Http/Teams/Get.php`.

use utopia_http::Response;

use appwrite_core::database::documents::{self, Team};
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::TeamModel;
use appwrite_core::{Error, ErrorType, Result};
use appwrite_core::{ok, params};

use crate::READ;

params! { Params {
    team_id: param!("teamId", Uid, "Team ID."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/teams/:teamId",
    name: "getTeam",
    sdk: "get",
    scopes: READ,
    summary: "Get team",
    description: "Get a team by its ID. All team members have read access for this resource.",
    group: "teams",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[ok!("team")],
    serve: Rust(action)
);

/// `GET /v1/teams/:teamId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let team = team_or_404(context, &params.team_id).await?;
    let attributes = context.team_attributes();
    let extension = context.team_model(&team);
    Ok(context.ok(&TeamModel { team: &team, attributes, extension: extension.as_deref() }))
}

/// `$dbForProject->getDocument('teams', $teamId)`, or `team_not_found`: a
/// team the caller may not read is not found either.
pub(crate) async fn team_or_404(context: &mut ActionContext<'_>, id: &str) -> Result<Team> {
    let db = context.db()?;
    documents::get::<Team>(&db, "teams", id).await?.ok_or_else(|| Error::new(ErrorType::TeamNotFound))
}
