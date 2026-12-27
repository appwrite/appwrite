//! `GET /v1/teams/:teamId/prefs`: `Modules/Teams/Http/Preferences/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::PreferencesModel;
use appwrite_core::{ok, params};

use crate::READ;
use crate::http::teams::get::team_or_404;

params! { Params {
    team_id: param!("teamId", Uid, "Team ID."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/teams/:teamId/prefs",
    name: "getTeamPreferences",
    sdk: "getPrefs",
    scopes: READ,
    summary: "Get team preferences",
    description: "Get the team's shared preferences by its unique ID. If a preference doesn't need to be shared by all team members, prefer storing them in [user preferences](https://appwrite.io/docs/references/cloud/client-web/account#getPrefs).",
    group: "teams",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[ok!("preferences")],
    serve: Rust(action)
);

/// `GET /v1/teams/:teamId/prefs`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let team = team_or_404(context, &params.team_id).await?;
    Ok(context.ok(&PreferencesModel::from(&team.prefs)))
}
