//! The Teams service (`src/Appwrite/Platform/Modules/Teams`).
//!
//! Its reads: the teams, a team, its preferences, its memberships and a
//! membership. Every route keeps the PHP contract: path, parameters and
//! validators (in declaration order), groups, scopes, status codes and
//! response models. The memberships apply the project's membership privacy
//! policy as PHP does.
//!
//! The write contracts are exported for the SDK. Only PHP executes them.
#![forbid(unsafe_code)]

use appwrite_core::platform::{Group, Labels, Module, Php, Route};
use utopia_http::Method;

/// The Teams module.
pub struct Teams;

const GROUPS: &[Group] = &[Group::Api, Group::Teams];
const WRITE: &[&str] = &["teams.write"];
const READ: &[&str] = &["teams.read"];

/// The team and membership reads start while the request is authenticated ([`read_ahead`]).
const LABELS: Labels = Labels { read_ahead: Some(read_ahead::read_ahead), ..Labels::NONE };

/// A Teams route: `METHOD "path"`, then its labels by name. No Teams read
/// has an alias, an event, an audit or a label.
macro_rules! route {
    (
        $method:ident $path:literal,
        name: $name:literal,
        sdk: $sdk:literal,
        scopes: $scopes:expr,
        summary: $summary:literal,
        description: $description:literal,
        group: $group:literal,
        auth: $auth:expr,
        params: $params:ident,
        responses: $responses:expr,
        $(abuse: $abuse:expr,)?
        action: $action:ident
    ) => {
        appwrite_core::route! {
            $crate::Method::$method, $path,
            namespace: "teams",
            name: $name,
            sdk: $sdk,
            scopes: $scopes,
            groups: $crate::GROUPS,
            labels: route!(@labels $action $(, $abuse)?),
            summary: $summary,
            description: $description,
            group: $group,
            auth: $auth,
            params: $params,
            responses: $responses,
            action: $action,
        }
    };
    (@labels php $(, $abuse:expr)?) => {
        $crate::Labels { $(abuse: $abuse,)? ..$crate::Labels::NONE }
    };
    (@labels $action:ident) => { $crate::LABELS };
}

mod http;
mod read_ahead;

impl Module for Teams {
    fn name(&self) -> &'static str {
        "teams"
    }

    fn routes(&self) -> Vec<Route> {
        http::ROUTES.to_vec()
    }

    fn php_routes(&self) -> &'static [Route<Php>] {
        http::WRITES
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Modules/Teams/Services/Http.php`: the reads, in the order it adds them.
    #[test]
    fn routes_keep_their_order() {
        let routes = Teams.routes();
        let routes: Vec<(&str, &str, &str, &str)> =
            routes.iter().map(|route| (route.method.as_str(), route.path, route.name, route.sdk_method)).collect();
        let expected = [
            ("GET", "/v1/teams/:teamId", "getTeam", "get"),
            ("GET", "/v1/teams", "listTeams", "list"),
            ("GET", "/v1/teams/:teamId/prefs", "getTeamPreferences", "getPrefs"),
            ("GET", "/v1/teams/:teamId/memberships/:membershipId", "getTeamMembership", "getMembership"),
            ("GET", "/v1/teams/:teamId/memberships", "listTeamMemberships", "listMemberships"),
        ];
        assert_eq!(routes, expected);
    }

    /// Every route is in the `api` and `teams` groups, needs `teams.read` and
    /// names no event, audit or label.
    #[test]
    fn routes_carry_the_php_labels() {
        for route in Teams.routes() {
            assert_eq!(route.groups, [Group::Api, Group::Teams], "{}", route.path);
            assert_eq!(route.scopes, ["teams.read"], "{}", route.path);
            assert_eq!(route.namespace, "teams", "{}", route.path);
            assert!(route.event.is_none() && route.audit.is_none(), "{}", route.path);
            assert!(route.aliases.is_empty(), "{}", route.path);
            assert!(!route.labels.dry_run && !route.labels.cache && route.labels.abuse.is_empty(), "{}", route.path);
        }
    }
}
