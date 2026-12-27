//! The Teams service (`src/Appwrite/Platform/Modules/Teams`).
//!
//! Its reads: the teams, a team, its preferences, its memberships and a
//! membership. Every route keeps the PHP contract: path, parameters and
//! validators (in declaration order), groups, scopes, status codes and
//! response models. The memberships apply the project's membership privacy
//! policy as PHP does.
//!
//! Invitations also use the project authentication policy.
#![forbid(unsafe_code)]

use appwrite_core::platform::{Audit, Group, Labels, Module, Route};
use utopia_http::Method;

/// The Teams module.
pub struct Teams;

const GROUPS: &[Group] = &[Group::Api, Group::Teams];
const WRITE: &[&str] = &["teams.write"];
const READ: &[&str] = &["teams.read"];

/// The team and membership reads start while the request is authenticated ([`read_ahead`]).
const LABELS: Labels = Labels { read_ahead: Some(read_ahead::read_ahead), ..Labels::NONE };

const UPDATE_AUDIT: Audit = Audit { event: "team.update", resource: "team/{response.$id}" };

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
        $(content_type: $content_type:literal,)?
        params: $params:ident,
        responses: $responses:expr,
        $(event: $event:literal, audit: $audit:expr,)?
        $(abuse: $abuse:expr,)?
        serve: $serve:ident $(($action:path))?
    ) => {
        appwrite_core::route! {
            $crate::Method::$method, $path,
            namespace: "teams",
            name: $name,
            sdk: $sdk,
            scopes: $scopes,
            $(event: Some($event), audit: Some($audit),)?
            groups: route!(@groups $method $(, $abuse)?),
            labels: route!(@labels $serve $method $(, $abuse)?),
            summary: $summary,
            description: $description,
            group: $group,
            auth: $auth,
            $(content_type: $content_type,)?
            params: $params,
            responses: $responses,
            serve: $serve $(($action))?,
        }
    };
    (@groups POST, $abuse:expr) => { &[$crate::Group::Api, $crate::Group::Teams, $crate::Group::Auth] };
    (@groups $method:ident $(, $abuse:expr)?) => { $crate::GROUPS };
    (@labels Rust GET) => { $crate::LABELS };
    (@labels Rust POST, $abuse:expr) => {
        $crate::Labels {
            authentication: Some(appwrite_core::platform::Authentication::Invites),
            dry_run: true,
            abuse: $abuse,
            ..$crate::Labels::NONE
        }
    };
    (@labels Rust $method:ident $(, $abuse:expr)?) => {
        $crate::Labels { dry_run: true, $(abuse: $abuse,)? ..$crate::Labels::NONE }
    };
}

mod http;
mod read_ahead;

pub use http::memberships::{get::get_membership, list::list_memberships};
pub use http::teams::update_name::update_name;

impl Module for Teams {
    fn name(&self) -> &'static str {
        "teams"
    }

    fn routes(&self) -> Vec<Route> {
        http::ROUTES.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Modules/Teams/Services/Http.php`: the routes, in the order it adds them.
    #[test]
    fn routes_keep_their_order() {
        let routes = Teams.routes();
        assert_eq!(routes.len(), 13);
        assert!(routes.iter().all(|route| route.spec().is_some()));
        assert!(routes.iter().all(Route::is_rust));
        let routes: Vec<(&str, &str, &str, &str)> = routes
            .iter()
            .filter(|route| route.is_rust())
            .map(|route| (route.method().as_str(), route.path(), route.name(), route.sdk_method()))
            .collect();
        let expected = [
            ("POST", "/v1/teams", "createTeam", "create"),
            ("GET", "/v1/teams/:teamId", "getTeam", "get"),
            ("GET", "/v1/teams", "listTeams", "list"),
            ("DELETE", "/v1/teams/:teamId", "deleteTeam", "delete"),
            ("PUT", "/v1/teams/:teamId", "updateTeamName", "updateName"),
            ("GET", "/v1/teams/:teamId/prefs", "getTeamPreferences", "getPrefs"),
            ("PUT", "/v1/teams/:teamId/prefs", "updateTeamPreferences", "updatePrefs"),
            ("POST", "/v1/teams/:teamId/memberships", "createTeamMembership", "createMembership"),
            ("GET", "/v1/teams/:teamId/memberships/:membershipId", "getTeamMembership", "getMembership"),
            ("GET", "/v1/teams/:teamId/memberships", "listTeamMemberships", "listMemberships"),
            ("PATCH", "/v1/teams/:teamId/memberships/:membershipId", "updateTeamMembership", "updateMembership"),
            ("DELETE", "/v1/teams/:teamId/memberships/:membershipId", "deleteTeamMembership", "deleteMembership"),
            (
                "PATCH",
                "/v1/teams/:teamId/memberships/:membershipId/status",
                "updateTeamMembershipStatus",
                "updateMembershipStatus",
            ),
        ];
        assert_eq!(routes, expected);
    }

    /// Live routes keep their PHP scope and delivery labels.
    #[test]
    fn routes_carry_the_php_labels() {
        for route in Teams.routes().into_iter().filter(Route::is_rust) {
            if route.name() == "createTeamMembership" {
                assert_eq!(route.groups(), [Group::Api, Group::Teams, Group::Auth]);
            } else {
                assert_eq!(route.groups(), GROUPS);
            }
            if route.method() != Method::GET {
                assert_eq!(
                    route.scopes(),
                    if route.name() == "updateTeamMembershipStatus" { &["public"][..] } else { WRITE }
                );
                assert!(route.labels().dry_run);
                assert!(route.audit().is_some() && route.event().is_some());
                continue;
            }
            assert_eq!(route.scopes(), READ);
            assert_eq!(route.namespace(), "teams", "{}", route.path());
            assert!(route.event().is_none() && route.audit().is_none(), "{}", route.path());
            assert!(route.aliases().is_empty(), "{}", route.path());
            assert!(
                !route.labels().dry_run && !route.labels().cache && route.labels().abuse.is_empty(),
                "{}",
                route.path()
            );
        }
    }
}
