//! The Users service (`src/Appwrite/Platform/Modules/Users`).
//!
//! Every route keeps the PHP contract: path, parameters and validators (in
//! declaration order), scopes, events, audits, status codes and response
//! models. Implementations are rewritten for efficiency: only the user
//! relations an action needs are loaded, related queries are pipelined on
//! one connection, writes are single statements and password hashing runs
//! on the blocking pool.

use appwrite_core::platform::{Audit, Group, Labels, Module, Route};
use utopia_http::Method;

/// The Users module.
pub struct Users;

const GROUPS: &[Group] = &[Group::Api, Group::Users];
const READ: &[&str] = &["users.read"];
const WRITE: &[&str] = &["users.write"];

const fn audit(event: &'static str, resource: &'static str) -> Option<Audit> {
    Some(Audit { event, resource })
}

/// A Users route: `METHOD "path"`, then its labels by name. A route without
/// an `event` or `audit` leaves it out. `dry_run: true` lets a shadow process
/// run the route's write as a dry run (`appwrite_core::shadow`).
macro_rules! route {
    (
        $method:ident $path:literal,
        name: $name:literal,
        sdk: $sdk:literal,
        scopes: $scopes:expr,
        $(
            summary: $summary:literal,
            description: $description:literal,
            group: $group:literal,
            auth: $auth:expr,
            $(content_type: $content_type:literal,)?
            params: $params:ident,
            responses: $responses:expr,
            $(public: $public:literal,)?
            $(sdk_aliases: $sdk_aliases:expr,)?
        )?
        $(event: $event:literal,)?
        $(audit: $audit:expr,)?
        $(dry_run: $dry_run:literal,)?
        $(serve: $serve:ident $(($handler:path))?)?
        $(action: $action:path)?
    ) => {
        appwrite_core::route! {
            $crate::Method::$method, $path,
            namespace: "users",
            name: $name,
            sdk: $sdk,
            scopes: $scopes,
            event: route!(@event $($event)?),
            audit: route!(@audit $($audit)?),
            groups: $crate::GROUPS,
            labels: route!(@labels $($dry_run)?),
            $(
                summary: $summary,
                description: $description,
                group: $group,
                auth: $auth,
                $(content_type: $content_type,)?
                params: $params,
                responses: $responses,
                $(public: $public,)?
                $(sdk_aliases: $sdk_aliases,)?
            )?
            $(serve: $serve $(($handler))?,)?
            $(action: $action,)?
        }
    };
    (@event) => { None };
    (@event $event:literal) => { Some($event) };
    (@audit) => { None };
    (@audit $audit:expr) => { $audit };
    (@labels) => { $crate::Labels::NONE };
    (@labels $dry_run:literal) => { $crate::Labels { dry_run: $dry_run, ..$crate::Labels::NONE } };
}

mod base;
mod http;

impl Module for Users {
    fn name(&self) -> &'static str {
        "users"
    }

    fn routes(&self) -> Vec<Route> {
        http::ROUTES.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_write_is_labelled_for_dry_runs_and_no_read_is() {
        for route in Users.routes() {
            let write = route.method().as_str() != "GET";
            assert_eq!(route.labels().dry_run, write, "{} {}", route.method().as_str(), route.path());
        }
    }

    #[test]
    fn routes_keep_their_order() {
        let routes = Users.routes();
        let routes: Vec<(&str, &str, &str)> =
            routes.iter().map(|route| (route.method().as_str(), route.path(), route.name())).collect();
        let expected = [
            ("POST", "/v1/users", "createUser"),
            ("POST", "/v1/users/argon2", "createArgon2User"),
            ("POST", "/v1/users/bcrypt", "createBcryptUser"),
            ("POST", "/v1/users/md5", "createMD5User"),
            ("POST", "/v1/users/sha", "createSHAUser"),
            ("POST", "/v1/users/phpass", "createPHPassUser"),
            ("POST", "/v1/users/scrypt", "createScryptUser"),
            ("POST", "/v1/users/scrypt-modified", "createScryptModifiedUser"),
            ("GET", "/v1/users", "listUsers"),
            ("GET", "/v1/users/:userId", "getUser"),
            ("DELETE", "/v1/users/:userId", "deleteUser"),
            ("PATCH", "/v1/users/:userId/status", "updateUserStatus"),
            ("PUT", "/v1/users/:userId/labels", "updateUserLabels"),
            ("PATCH", "/v1/users/:userId/impersonator", "updateUserImpersonator"),
            ("PATCH", "/v1/users/:userId/name", "updateUserName"),
            ("PATCH", "/v1/users/:userId/password", "updateUserPassword"),
            ("DELETE", "/v1/users/:userId/password", "deleteUserPassword"),
            ("PATCH", "/v1/users/:userId/email", "updateUserEmail"),
            ("PATCH", "/v1/users/:userId/phone", "updateUserPhone"),
            ("PATCH", "/v1/users/:userId/verification", "updateUserEmailVerification"),
            ("PATCH", "/v1/users/:userId/verification/phone", "updateUserPhoneVerification"),
            ("PATCH", "/v1/users/:userId/mfa", "updateUserMFA"),
            ("GET", "/v1/users/:userId/prefs", "getUserPrefs"),
            ("PATCH", "/v1/users/:userId/prefs", "updateUserPrefs"),
            ("POST", "/v1/users/:userId/targets", "createUserTarget"),
            ("GET", "/v1/users/:userId/targets", "listUserTargets"),
            ("GET", "/v1/users/:userId/targets/:targetId", "getUserTarget"),
            ("PATCH", "/v1/users/:userId/targets/:targetId", "updateUserTarget"),
            ("DELETE", "/v1/users/:userId/targets/:targetId", "deleteUserTarget"),
            ("POST", "/v1/users/:userId/sessions", "createUserSession"),
            ("GET", "/v1/users/:userId/sessions", "listUserSessions"),
            ("DELETE", "/v1/users/:userId/sessions/:sessionId", "deleteUserSession"),
            ("DELETE", "/v1/users/:userId/sessions", "deleteUserSessions"),
            ("POST", "/v1/users/:userId/tokens", "createUserToken"),
            ("POST", "/v1/users/:userId/jwts", "createUserJWT"),
            ("GET", "/v1/users/:userId/memberships", "listUserMemberships"),
            ("GET", "/v1/users/identities", "listIdentities"),
            ("DELETE", "/v1/users/identities/:identityId", "deleteIdentity"),
            ("GET", "/v1/users/:userId/mfa/factors", "listUserMFAFactors"),
            ("GET", "/v1/users/:userId/mfa/challenges/:challengeId", "getUserMFAChallenge"),
            ("GET", "/v1/users/:userId/mfa/recovery-codes", "getUserMFARecoveryCodes"),
            ("PATCH", "/v1/users/:userId/mfa/recovery-codes", "createUserMFARecoveryCodes"),
            ("PUT", "/v1/users/:userId/mfa/recovery-codes", "updateUserMFARecoveryCodes"),
            ("DELETE", "/v1/users/:userId/mfa/authenticators/:type", "deleteUserMFAAuthenticator"),
            ("GET", "/v1/users/:userId/passkeys", "listUserPasskeys"),
            ("GET", "/v1/users/:userId/passkeys/:passkeyId", "getUserPasskey"),
            ("PATCH", "/v1/users/:userId/passkeys/:passkeyId", "updateUserPasskey"),
            ("DELETE", "/v1/users/:userId/passkeys/:passkeyId", "deleteUserPasskey"),
        ];
        assert_eq!(routes, expected);
    }
}
