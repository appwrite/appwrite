use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{Php, Route};
use appwrite_core::{ok, param, params};

use crate::WRITE;
use crate::http::write::Field::Assoc;

params! { spec Params {
    param!("teamId", Uid, "Team ID."),
    param!("prefs", Assoc, "Prefs key-value JSON object."),
} }

pub const ROUTE: Route<Php> = route!(
    PUT "/v1/teams/:teamId/prefs",
    name: "updateTeamPreferences",
    sdk: "updatePrefs",
    scopes: WRITE,
    summary: "Update team preferences",
    description: "Update the team's preferences by its unique ID. The object you pass is stored as is and replaces any previous value. The maximum allowed prefs size is 64kB and throws an error if exceeded.",
    group: "teams",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[ok!("preferences")],
    action: php
);
