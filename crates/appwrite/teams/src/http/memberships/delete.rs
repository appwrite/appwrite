use appwrite_core::platform::Route;
use appwrite_core::platform::params::Uid;
use appwrite_core::{param, params};

use crate::WRITE;

params! { spec Params {
    param!("teamId", Uid, "Team ID."),
    param!("membershipId", Uid, "Membership ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/teams/:teamId/memberships/:membershipId",
    name: "deleteTeamMembership",
    sdk: "deleteMembership",
    scopes: WRITE,
    summary: "Delete team membership",
    description: "This endpoint allows a user to leave a team or for a team owner to delete the membership of any other team member. You can also use this endpoint to delete a user membership even if it is not accepted.",
    group: "memberships",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Php
);
