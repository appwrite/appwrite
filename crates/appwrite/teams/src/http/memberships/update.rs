use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{Php, Route};
use appwrite_core::{ok, param, params};

use crate::WRITE;
use crate::http::write::Field::MembershipRoles;

params! { spec Params {
    param!("teamId", Uid, "Team ID."),
    param!("membershipId", Uid, "Membership ID."),
    param!("roles", MembershipRoles, "An array of strings. Use this param to set the user's roles in the team. A role can be any string. Learn more about [roles and permissions](https://appwrite.io/docs/permissions). Maximum of 100 roles are allowed, each 81 characters long."),
} }

pub const ROUTE: Route<Php> = route!(
    PATCH "/v1/teams/:teamId/memberships/:membershipId",
    name: "updateTeamMembership",
    sdk: "updateMembership",
    scopes: WRITE,
    summary: "Update team membership",
    description: "Modify the roles of a team member. Only team members with the owner role have access to this endpoint. Learn more about [roles and permissions](https://appwrite.io/docs/permissions).\n",
    group: "memberships",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[ok!("membership")],
    action: php
);
