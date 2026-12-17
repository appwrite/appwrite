use appwrite_core::platform::{Php, Route};
use appwrite_core::{param, params};

use crate::WRITE;
use crate::http::write::Field::{CustomId, Name, OwnerRoles};

params! { spec Params {
    param!("teamId", CustomId, "Team ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Name, "Team name. Max length: 128 chars."),
    param!("roles", OwnerRoles, "Array of strings. Use this param to set the roles in the team for the user who created it. The default role is **owner**. A role can be any string. Learn more about [roles and permissions](https://appwrite.io/docs/permissions). Maximum of 100 roles are allowed, each 81 characters long."),
} }

pub const ROUTE: Route<Php> = route!(
    POST "/v1/teams",
    name: "createTeam",
    sdk: "create",
    scopes: WRITE,
    summary: "Create team",
    description: "Create a new team. The user who creates the team will automatically be assigned as the owner of the team. Only the users with the owner role can invite new members, add new owners and delete or update the team.",
    group: "teams",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[(201, "team")],
    action: php
);
