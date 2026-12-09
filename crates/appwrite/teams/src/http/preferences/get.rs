//! `GET /v1/teams/:teamId/prefs`: `Modules/Teams/Http/Preferences/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::prefs_value;
use appwrite_core::validators::uid;

use crate::READ;
use crate::http::teams::get::team_or_404;

pub const ROUTE: Route = route!(
    GET "/v1/teams/:teamId/prefs",
    name: "getTeamPreferences",
    sdk: "getPrefs",
    scopes: READ,
    action: action
);

/// `GET /v1/teams/:teamId/prefs`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let team_id = context.required_str("teamId", &uid())?;
    let team = team_or_404(context, &team_id).await?;
    Ok(context.ok(&prefs_value(&team.prefs)))
}
