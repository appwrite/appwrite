use appwrite_core::platform::Route;
use appwrite_core::platform::params::Uid;
use appwrite_core::{param, params};

use crate::WRITE;

params! { spec Params {
    param!("teamId", Uid, "Team ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/teams/:teamId",
    name: "deleteTeam",
    sdk: "delete",
    scopes: WRITE,
    summary: "Delete team",
    description: "Delete a team using its ID. Only team members with the owner role can delete the team.",
    group: "teams",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Php
);
