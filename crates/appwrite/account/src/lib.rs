//! The Account service (`src/Appwrite/Platform/Modules/Account`).
//!
//! The routes a signed-in user reads their own account with, and the writes
//! that need no message, no new session and no OAuth provider. Every route
//! keeps the PHP contract: path, parameters and validators (in declaration
//! order), groups, scopes, labels, events, audits, status codes and response
//! models. The user, the session and the impersonated user are the
//! request's own (`appwrite_core::platform::Context`), resolved by the `api`
//! group's hooks; nothing here loads them again.
//!
//! The routes that sign in, send a message or write a cookie stay on PHP.

mod http;

use appwrite_core::action;
use appwrite_core::platform::{Audit, Authentication, Group, Impersonation, Labels, Limit, Module, Part, Route};
use utopia_http::Method;

/// The Account module.
pub struct Account;

const GROUPS: &[Group] = &[Group::Api, Group::Account];
const GROUPS_MFA: &[Group] = &[Group::Api, Group::Account, Group::Mfa];
const GROUPS_MFA_PROTECTED: &[Group] = &[Group::Api, Group::Account, Group::MfaProtected];
const GROUPS_RECENT_SESSION: &[Group] = &[Group::Api, Group::Account, Group::RecentSession];
const GROUPS_AUTH: &[Group] = &[Group::Api, Group::Account, Group::Auth];
const ACCOUNT: &[&str] = &["account"];

/// `APP_LIMIT_WRITE_RATE_DEFAULT * 2` JWTs per user in
/// `APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT` seconds.
const JWT_LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 120, 60)];

const fn audit(event: &'static str, resource: &'static str) -> Option<Audit> {
    Some(Audit { event, resource })
}

/// An Account route: `METHOD "path"`, then its labels by name. A route in
/// the `api` and `account` groups alone, with no alias, event, audit or
/// label, leaves them out.
macro_rules! route {
    (
        $method:ident $path:literal,
        $(aliases: $aliases:expr,)?
        name: $name:literal,
        sdk: $sdk:literal,
        scopes: $scopes:expr,
        $(event: $event:literal,)?
        $(audit: $audit:expr,)?
        $(groups: $groups:expr,)?
        $(labels: $labels:expr,)?
        action: $action:path
    ) => {
        Route {
            method: Method::$method,
            path: $path,
            aliases: None::<&[&str]> $(.or(Some($aliases)))?.unwrap_or(&[]),
            name: $name,
            namespace: "account",
            sdk_method: $sdk,
            scopes: $scopes,
            event: None $(.or(Some($event)))?,
            audit: None $(.or($audit))?,
            groups: None $(.or(Some($groups)))?.unwrap_or(GROUPS),
            labels: None $(.or(Some($labels)))?.unwrap_or(Labels::NONE),
            action: action!($action),
        }
    };
}

impl Module for Account {
    fn name(&self) -> &'static str {
        "account"
    }

    fn routes(&self) -> Vec<Route> {
        use http::*;
        vec![
            // Account
            route!(
                GET "/v1/account",
                name: "get",
                sdk: "get",
                scopes: ACCOUNT,
                action: account::get
            ),
            route!(
                GET "/v1/account/prefs",
                name: "getPrefs",
                sdk: "getPrefs",
                scopes: ACCOUNT,
                action: account::prefs
            ),
            route!(
                PATCH "/v1/account/name",
                name: "updateName",
                sdk: "updateName",
                scopes: ACCOUNT,
                event: "users.[userId].update.name",
                audit: audit("user.update", "user/{response.$id}"),
                action: account::update_name
            ),
            route!(
                PATCH "/v1/account/prefs",
                name: "updatePrefs",
                sdk: "updatePrefs",
                scopes: ACCOUNT,
                event: "users.[userId].update.prefs",
                audit: audit("user.update", "user/{response.$id}"),
                action: account::update_prefs
            ),
            // Sessions
            route!(
                GET "/v1/account/sessions",
                name: "listSessions",
                sdk: "listSessions",
                scopes: ACCOUNT,
                action: sessions::list
            ),
            route!(
                GET "/v1/account/sessions/:sessionId",
                name: "getSession",
                sdk: "getSession",
                scopes: ACCOUNT,
                action: sessions::get
            ),
            // An impersonator gets a JWT of their own session.
            route!(
                POST "/v1/account/jwts",
                aliases: &["/v1/account/jwt"],
                name: "createJWT",
                sdk: "createJWT",
                scopes: ACCOUNT,
                groups: GROUPS_AUTH,
                labels: Labels {
                    abuse: JWT_LIMITS,
                    authentication: Some(Authentication::Jwt),
                    impersonation: Some(Impersonation::Allow),
                    ..Labels::NONE
                },
                action: jwts::create
            ),
            // Identities and memberships
            route!(
                GET "/v1/account/identities",
                name: "listIdentities",
                sdk: "listIdentities",
                scopes: ACCOUNT,
                action: identities::list
            ),
            route!(
                DELETE "/v1/account/identities/:identityId",
                name: "deleteIdentity",
                sdk: "deleteIdentity",
                scopes: ACCOUNT,
                event: "users.[userId].identities.[identityId].delete",
                audit: audit("identity.delete", "identity/{request.$identityId}"),
                action: identities::delete
            ),
            route!(
                GET "/v1/account/memberships",
                name: "listMemberships",
                sdk: "listMemberships",
                scopes: ACCOUNT,
                action: memberships::list
            ),
            // MFA
            route!(
                PATCH "/v1/account/mfa",
                name: "updateMFA",
                sdk: "updateMFA",
                scopes: ACCOUNT,
                event: "users.[userId].update.mfa",
                audit: audit("user.update", "user/{response.$id}"),
                action: mfa::update
            ),
            route!(
                GET "/v1/account/mfa/factors",
                name: "listMFAFactors",
                sdk: "listMfaFactors",
                scopes: ACCOUNT,
                groups: GROUPS_MFA,
                action: mfa::factors
            ),
            route!(
                GET "/v1/account/mfa/recovery-codes",
                name: "getMFARecoveryCodes",
                sdk: "getMfaRecoveryCodes",
                scopes: ACCOUNT,
                groups: GROUPS_MFA_PROTECTED,
                labels: Labels { impersonation: Some(Impersonation::Deny), ..Labels::NONE },
                action: mfa::recovery_codes
            ),
            route!(
                POST "/v1/account/mfa/recovery-codes",
                name: "createMFARecoveryCodes",
                sdk: "createMfaRecoveryCodes",
                scopes: ACCOUNT,
                event: "users.[userId].update.mfa",
                audit: audit("user.update", "user/{response.$id}"),
                action: mfa::create_recovery_codes
            ),
            route!(
                PATCH "/v1/account/mfa/recovery-codes",
                name: "updateMFARecoveryCodes",
                sdk: "updateMfaRecoveryCodes",
                scopes: ACCOUNT,
                event: "users.[userId].update.mfa",
                audit: audit("user.update", "user/{response.$id}"),
                groups: GROUPS_MFA_PROTECTED,
                action: mfa::update_recovery_codes
            ),
            route!(
                DELETE "/v1/account/mfa/authenticators/:type",
                name: "deleteMFAAuthenticator",
                sdk: "deleteMfaAuthenticator",
                scopes: ACCOUNT,
                event: "users.[userId].delete.mfa",
                audit: audit("user.update", "user/{user.$id}"),
                groups: GROUPS_MFA_PROTECTED,
                action: mfa::delete_authenticator
            ),
            // Passkeys
            route!(
                GET "/v1/account/passkeys",
                name: "listPasskeys",
                sdk: "listPasskeys",
                scopes: ACCOUNT,
                action: passkeys::list
            ),
            route!(
                GET "/v1/account/passkeys/:passkeyId",
                name: "getPasskey",
                sdk: "getPasskey",
                scopes: ACCOUNT,
                action: passkeys::get
            ),
            route!(
                PATCH "/v1/account/passkeys/:passkeyId",
                name: "updatePasskey",
                sdk: "updatePasskey",
                scopes: ACCOUNT,
                audit: audit("passkey.update", "user/{user.$id}"),
                action: passkeys::update
            ),
            route!(
                DELETE "/v1/account/passkeys/:passkeyId",
                name: "deletePasskey",
                sdk: "deletePasskey",
                scopes: ACCOUNT,
                audit: audit("passkey.delete", "user/{user.$id}"),
                groups: GROUPS_RECENT_SESSION,
                action: passkeys::delete
            ),
            // Devices. Guests read their device too: `sessions.write` is the
            // one scope of this service their role holds.
            route!(
                GET "/v1/account/devices/:deviceId",
                name: "getDevice",
                sdk: "getDevice",
                scopes: &["sessions.write"],
                action: devices::get
            ),
        ]
    }
}
