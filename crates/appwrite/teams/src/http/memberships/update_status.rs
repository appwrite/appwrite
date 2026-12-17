use appwrite_core::platform::params::{RequiredText, Uid};
use appwrite_core::platform::{Limit, Part, Php, Route};
use appwrite_core::{ok, param, params};

params! { spec Params {
    param!("teamId", Uid, "Team ID."),
    param!("membershipId", Uid, "Membership ID."),
    param!("userId", Uid, "User ID."),
    param!("secret", RequiredText(256), "Secret key."),
} }

pub const ROUTE: Route<Php> = route!(
    PATCH "/v1/teams/:teamId/memberships/:membershipId/status",
    name: "updateTeamMembershipStatus",
    sdk: "updateMembershipStatus",
    scopes: &["public"],
    summary: "Update team membership status",
    description: "Use this endpoint to allow a user to accept an invitation to join a team after being redirected back to your app from the invitation email received by the user.\n\nIf the request is successful, a session for the user is automatically created.\n",
    group: "memberships",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[ok!("membership")],
    abuse: &[Limit::attempts(&[Part::Ip, Part::Url], 10, 3600)],
    action: php
);
