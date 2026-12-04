//! The Account service (`src/Appwrite/Platform/Modules/Account`).
//!
//! The routes a signed-in user reads their own account with. Every route
//! keeps the PHP contract: path, parameters and validators (in declaration
//! order), groups, scopes, labels, status codes and response models. The
//! user, the session and the impersonated user are the request's own
//! (`appwrite_core::platform::Context`), resolved by the `api` group's
//! hooks; nothing here loads them again.
//!
//! The routes that write, sign in or send a message stay on PHP.

mod http;

use appwrite_core::action;
use appwrite_core::platform::{Group, Impersonation, Labels, Module, Route};
use utopia_http::Method;

/// The Account module.
pub struct Account;

const GROUPS: &[Group] = &[Group::Api, Group::Account];
const GROUPS_MFA: &[Group] = &[Group::Api, Group::Account, Group::Mfa];
const GROUPS_MFA_PROTECTED: &[Group] = &[Group::Api, Group::Account, Group::MfaProtected];
const ACCOUNT: &[&str] = &["account"];

/// An Account read: `GET "path"`, then its labels by name. A route in the
/// `api` and `account` groups alone, with no label, leaves them out.
macro_rules! route {
    (
        GET $path:literal,
        name: $name:literal,
        sdk: $sdk:literal,
        scopes: $scopes:expr,
        $(groups: $groups:expr,)?
        $(labels: $labels:expr,)?
        action: $action:path
    ) => {
        Route {
            method: Method::GET,
            path: $path,
            aliases: &[],
            name: $name,
            namespace: "account",
            sdk_method: $sdk,
            scopes: $scopes,
            event: None,
            audit: None,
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
            // Identities and memberships
            route!(
                GET "/v1/account/identities",
                name: "listIdentities",
                sdk: "listIdentities",
                scopes: ACCOUNT,
                action: identities::list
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
