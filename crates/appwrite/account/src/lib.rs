//! The Account service (`src/Appwrite/Platform/Modules/Account`).
//!
//! The routes a signed-in user reads their own account with, the writes on
//! it (among them the ones that end sessions or the account, which delete the
//! session cookies), and the sign-up and sign-in routes: the account,
//! anonymous, email and password, token, ID token and OAuth2 sessions, and the email,
//! magic URL, phone and OAuth2 tokens. Every route
//! keeps the PHP contract: path, parameters and validators (in declaration
//! order), groups, scopes, labels, events, audits, status codes and response
//! models. The user, the session and the impersonated user are the
//! request's own (`appwrite_core::platform::Context`), resolved by the `api`
//! group's hooks; nothing here loads them again.
//!
//! OAuth2 sign-ins and session extensions are served for the providers
//! [`oauth2`] has ported (the others are refused, so PHP serves them). Native
//! ID token sign-ins support Apple and Google. Passkey sign-in uses a challenge
//! and a short-lived token.
#![forbid(unsafe_code)]

use appwrite_core::platform::{Audit, Group, Labels, Limit, Module, Part, Route};
use utopia_http::Method;

/// The Account module.
pub struct Account;

const GROUPS: &[Group] = &[Group::Api, Group::Account];
const GROUPS_MFA: &[Group] = &[Group::Api, Group::Account, Group::Mfa];
const GROUPS_MFA_PROTECTED: &[Group] = &[Group::Api, Group::Account, Group::MfaProtected];
const GROUPS_RECENT_SESSION: &[Group] = &[Group::Api, Group::Account, Group::RecentSession];
const GROUPS_AUTH_RECENT_SESSION: &[Group] = &[Group::Api, Group::Account, Group::Auth, Group::RecentSession];
const GROUPS_AUTH: &[Group] = &[Group::Api, Group::Account, Group::Auth];
const GROUPS_AUTH_SESSION: &[Group] = &[Group::Api, Group::Account, Group::Auth, Group::Session];
const GROUPS_SESSION: &[Group] = &[Group::Api, Group::Account, Group::Session];
const ACCOUNT: &[&str] = &["account"];
const SESSIONS_WRITE: &[&str] = &["sessions.write"];
const PUBLIC: &[&str] = &["public"];
const TARGETS_WRITE: &[&str] = &["targets.write"];

/// `APP_LIMIT_WRITE_RATE_DEFAULT * 2` JWTs per user in
/// `APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT` seconds.
const JWT_LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 120, 60)];

/// 100 session deletions per IP in `Limit::attempts()`'s default hour.
const SESSION_DELETE_LIMITS: &[Limit] = &[Limit::attempts(&[Part::Url, Part::Ip], 100, 3600)];

const fn audit(event: &'static str, resource: &'static str) -> Option<Audit> {
    Some(Audit { event, resource })
}

/// An Account route: `METHOD "path"`, then its labels by name. A route in
/// the `api` and `account` groups alone, with no alias, event, audit or
/// label, leaves them out. `dry_run: true` lets a shadow process run the
/// route's write as a dry run (`appwrite_core::shadow`).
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
        $(dry_run: $dry_run:literal,)?
        $(
            summary: $summary:literal,
            description: $description:literal,
            group: $group:literal,
            auth: $auth:expr,
            $(preview_only_platforms: $preview_only_platforms:expr,)?
            $(method_type: $method_type:expr,)?
            $(content_type: $content_type:expr,)?
            params: $params:ident,
            responses: $responses:expr,
            $(sdk_options: $options:expr,)?
            $(sdk_current: $sdk_current:literal,)?
            $(sdk_aliases: $sdk_aliases:expr,)?
        )?
        serve: $serve:ident $(($handler:path))?
    ) => {
        appwrite_core::route! {
            $crate::Method::$method, $path,
            namespace: if $sdk.is_empty() { "" } else { "account" },
            aliases: route!(@aliases $($aliases)?),
            name: $name,
            sdk: $sdk,
            scopes: $scopes,
            event: route!(@event $($event)?),
            audit: route!(@audit $($audit)?),
            groups: route!(@groups $($groups)?),
            labels: route!(@labels [$($labels)?] [$($dry_run)?]),
            $(
                summary: $summary,
                description: $description,
                group: $group,
                auth: $auth,
                $(preview_only_platforms: $preview_only_platforms,)?
                $(method_type: $method_type,)?
                $(content_type: $content_type,)?
                params: $params,
                responses: $responses,
                $(sdk_options: $options,)?
                $(sdk_current: $sdk_current,)?
                $(sdk_aliases: $sdk_aliases,)?
            )?
            serve: $serve $(($handler))?,
        }
    };
    (@aliases) => { &[] };
    (@aliases $aliases:expr) => { $aliases };
    (@event) => { None };
    (@event $event:literal) => { Some($event) };
    (@audit) => { None };
    (@audit $audit:expr) => { $audit };
    (@groups) => { $crate::GROUPS };
    (@groups $groups:expr) => { $groups };
    (@labels [] []) => { $crate::Labels::NONE };
    (@labels [$labels:expr] []) => { $labels };
    (@labels [] [$dry_run:literal]) => { $crate::Labels { dry_run: $dry_run, ..$crate::Labels::NONE } };
    (@labels [$labels:expr] [$dry_run:literal]) => { $crate::Labels { dry_run: $dry_run, ..$labels } };
}

mod base;
mod changes;
#[doc(hidden)]
pub mod directory;
mod http;
pub mod id_token;
mod identities;
mod links;
pub mod mock;
#[doc(hidden)]
pub mod oauth2;
mod passkeys;
mod receipts;
pub mod unported;
mod url;

impl Module for Account {
    fn name(&self) -> &'static str {
        "account"
    }

    fn routes(&self) -> Vec<Route> {
        http::ROUTES.iter().map(|(route, _)| route.clone()).collect()
    }

    fn rust_routes(&self) -> std::vec::IntoIter<Route> {
        let mut routes: Vec<_> = http::ROUTES.iter().filter(|(route, _)| route.is_rust()).collect();
        routes.sort_unstable_by_key(|(_, order)| *order);
        routes.into_iter().map(|(route, _)| route.clone()).collect::<Vec<_>>().into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_write_is_labelled_for_dry_runs_and_no_read_is() {
        for route in Account.rust_routes() {
            let write = route.method().as_str() != "GET";
            // Receipts are written to the Console's database, which refuses dry runs.
            let console_only = route.name() == "updateReceipts";
            assert_eq!(route.labels().dry_run, write && !console_only, "{} {}", route.method().as_str(), route.path());
        }
    }

    #[test]
    fn routes_keep_their_order() {
        let routes: Vec<_> = Account.rust_routes().collect();
        let routes: Vec<(&str, &str, &str)> =
            routes.iter().map(|route| (route.method().as_str(), route.path(), route.name())).collect();
        let expected = [
            ("GET", "/v1/account", "get"),
            ("GET", "/v1/account/prefs", "getPrefs"),
            ("DELETE", "/v1/account", "delete"),
            ("PATCH", "/v1/account/name", "updateName"),
            ("PATCH", "/v1/account/prefs", "updatePrefs"),
            ("PATCH", "/v1/account/status", "updateStatus"),
            ("GET", "/v1/account/sessions", "listSessions"),
            ("GET", "/v1/account/sessions/:sessionId", "getSession"),
            ("DELETE", "/v1/account/sessions", "deleteSessions"),
            ("DELETE", "/v1/account/sessions/:sessionId", "deleteSession"),
            ("PATCH", "/v1/account/sessions/:sessionId", "updateSession"),
            ("POST", "/v1/account/jwts", "createJWT"),
            ("GET", "/v1/account/identities", "listIdentities"),
            ("DELETE", "/v1/account/identities/:identityId", "deleteIdentity"),
            ("GET", "/v1/account/memberships", "listMemberships"),
            ("PATCH", "/v1/account/mfa", "updateMFA"),
            ("GET", "/v1/account/mfa/factors", "listMFAFactors"),
            ("GET", "/v1/account/mfa/recovery-codes", "getMFARecoveryCodes"),
            ("POST", "/v1/account/mfa/recovery-codes", "createMFARecoveryCodes"),
            ("PATCH", "/v1/account/mfa/recovery-codes", "updateMFARecoveryCodes"),
            ("DELETE", "/v1/account/mfa/authenticators/:type", "deleteMFAAuthenticator"),
            ("POST", "/v1/account/mfa/authenticators/:type", "createMFAAuthenticator"),
            ("PUT", "/v1/account/mfa/authenticators/:type", "updateMFAAuthenticator"),
            ("POST", "/v1/account/mfa/challenges", "createMFAChallenge"),
            ("PUT", "/v1/account/mfa/challenges", "updateMFAChallenge"),
            ("GET", "/v1/account/passkeys", "listPasskeys"),
            ("GET", "/v1/account/passkeys/:passkeyId", "getPasskey"),
            ("PATCH", "/v1/account/passkeys/:passkeyId", "updatePasskey"),
            ("DELETE", "/v1/account/passkeys/:passkeyId", "deletePasskey"),
            ("GET", "/v1/account/devices/:deviceId", "getDevice"),
            ("POST", "/v1/account/targets/push", "createPushTarget"),
            ("PUT", "/v1/account/targets/:targetId/push", "updatePushTarget"),
            ("DELETE", "/v1/account/targets/:targetId/push", "deletePushTarget"),
            ("POST", "/v1/account", "create"),
            ("POST", "/v1/account/sessions/anonymous", "createAnonymousSession"),
            ("POST", "/v1/account/sessions/email", "createEmailPasswordSession"),
            ("POST", "/v1/account/sessions/token", "createSession"),
            ("PUT", "/v1/account/sessions/magic-url", "updateMagicURLSession"),
            ("PUT", "/v1/account/sessions/phone", "updatePhoneSession"),
            ("POST", "/v1/account/tokens/email", "createEmailToken"),
            ("POST", "/v1/account/tokens/magic-url", "createMagicURLToken"),
            ("POST", "/v1/account/tokens/phone", "createPhoneToken"),
            ("GET", "/v1/account/sessions/oauth2/:provider", "createOAuth2Session"),
            ("GET", "/v1/account/tokens/oauth2/:provider", "createOAuth2Token"),
            ("GET", "/v1/account/sessions/oauth2/callback/:provider/:projectId", "getOAuth2Callback"),
            ("POST", "/v1/account/sessions/oauth2/callback/:provider/:projectId", "createOAuth2Callback"),
            ("GET", "/v1/account/sessions/oauth2/:provider/redirect", "getOAuth2Redirect"),
            ("PATCH", "/v1/account/email", "updateEmail"),
            ("PATCH", "/v1/account/password", "updatePassword"),
            ("PATCH", "/v1/account/phone", "updatePhone"),
            ("POST", "/v1/account/verifications/email", "createEmailVerification"),
            ("PUT", "/v1/account/verifications/email", "updateEmailVerification"),
            ("POST", "/v1/account/verifications/email/otp", "createEmailVerificationOTP"),
            ("PUT", "/v1/account/verifications/email/otp", "updateEmailVerificationOTP"),
            ("POST", "/v1/account/verifications/phone", "createPhoneVerification"),
            ("PUT", "/v1/account/verifications/phone", "updatePhoneVerification"),
            ("POST", "/v1/account/recovery", "createRecovery"),
            ("PUT", "/v1/account/recovery", "updateRecovery"),
            ("POST", "/v1/account/recovery/otp", "createRecoveryOTP"),
            ("PUT", "/v1/account/recovery/otp", "updateRecoveryOTP"),
            ("GET", "/v1/account/tokens/qr/:tokenId", "getQRToken"),
            ("GET", "/v1/account/tokens/qr/:tokenId/status", "getQRTokenStatus"),
            ("POST", "/v1/account/sessions/id-token", "createIdTokenSession"),
            ("POST", "/v1/account/tokens/passkey", "createPasskeyToken"),
            ("PUT", "/v1/account/tokens/passkey", "updatePasskeyToken"),
            ("POST", "/v1/account/devices", "createDevice"),
            ("PATCH", "/v1/account/devices/:deviceId/session", "updateDeviceSession"),
            ("DELETE", "/v1/account/devices/:deviceId", "deleteDevice"),
            ("POST", "/v1/account/passkeys", "createPasskey"),
            ("PUT", "/v1/account/passkeys/:passkeyId/verification", "updatePasskeyVerification"),
            ("POST", "/v1/account/tokens/qr", "createQRToken"),
            ("PATCH", "/v1/account/tokens/qr/:tokenId/status", "updateQRTokenStatus"),
            ("PATCH", "/v1/account/receipts/:type", "updateReceipts"),
        ];
        assert_eq!(routes, expected);
    }
}
