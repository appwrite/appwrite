use appwrite_core::platform::params::{Text, Uid};
use appwrite_core::platform::{Limit, Part, Php, Route};
use appwrite_core::{param, params};

use crate::WRITE;
use crate::http::write::Field::{
    MembershipRoles, OptionalCustomId, OptionalEmail, OptionalPhone, OptionalRedirect, OptionalUid,
};

params! { spec Params {
    param!("teamId", Uid, "Team ID."),
    param!("email", OptionalEmail, "Email of the new team member."),
    param!("userId", OptionalUid, "ID of the user to be added to a team."),
    param!("phone", OptionalPhone, "Phone number. Format this number with a leading '+' and a country code, e.g., +16175551212."),
    param!("roles", MembershipRoles, "Array of strings. Use this param to set the user roles in the team. A role can be any string. Learn more about [roles and permissions](https://appwrite.io/docs/permissions). Maximum of 100 roles are allowed, each 81 characters long."),
    param!("url", OptionalRedirect, "URL to redirect the user back to your app from the invitation email. This parameter is not required when an API key is supplied. Only URLs from hostnames in your project platform list are allowed. This requirement helps to prevent an [open redirect](https://cheatsheetseries.owasp.org/cheatsheets/Unvalidated_Redirects_and_Forwards_Cheat_Sheet.html) attack against your project API."),
    param!("name", Text(128, ""), "Name of the new team member. Max length: 128 chars."),
    param!("membershipId", OptionalCustomId, "Membership ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
} }

pub const ROUTE: Route<Php> = route!(
    POST "/v1/teams/:teamId/memberships",
    name: "createTeamMembership",
    sdk: "createMembership",
    scopes: WRITE,
    summary: "Create team membership",
    description: "Invite a new member to join your team. Provide an ID for existing users, or invite unregistered users using an email or phone number. If initiated from a Client SDK, Appwrite will send an email or sms with a link to join the team to the invited user, and an account will be created for them if one doesn't exist. If initiated from a Server SDK, the new member will be added automatically to the team.\n\nYou only need to provide one of a user ID, email, or phone number. Appwrite will prioritize accepting the user ID > email > phone number if you provide more than one of these parameters.\n\nUse the `url` parameter to redirect the user from the invitation email to your app. After the user is redirected, use the [Update Team Membership Status](https://appwrite.io/docs/references/cloud/client-web/teams#updateMembershipStatus) endpoint to allow the user to accept the invitation to the team. \n\nPlease note that to avoid a [Redirect Attack](https://github.com/OWASP/CheatSheetSeries/blob/master/cheatsheets/Unvalidated_Redirects_and_Forwards_Cheat_Sheet.md) Appwrite will accept the only redirect URLs under the domains you have added as a platform on the Appwrite Console.\n",
    group: "memberships",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[(201, "membership")],
    abuse: &[Limit::attempts(&[Part::Url, Part::Ip], 10, 3600)],
    action: php
);
