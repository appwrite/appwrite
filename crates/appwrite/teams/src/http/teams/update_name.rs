use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{Php, Route};
use appwrite_core::{ok, param, params};

use crate::WRITE;
use crate::http::write::Field::Name;

params! { spec Params {
    param!("teamId", Uid, "Team ID."),
    param!("name", Name, "New team name. Max length: 128 chars."),
} }

pub const ROUTE: Route<Php> = route!(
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
    action: php
);
