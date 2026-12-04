//! The Users service (`src/Appwrite/Platform/Modules/Users`).
//!
//! Every route keeps the PHP contract: path, parameters and validators (in
//! declaration order), scopes, events, audits, status codes and response
//! models. Implementations are rewritten for efficiency: only the user
//! relations an action needs are loaded, related queries are pipelined on
//! one connection, writes are single statements and password hashing runs
//! on the blocking pool.

mod base;
mod http;

use appwrite_core::action;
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
        $(event: $event:literal,)?
        $(audit: $audit:expr,)?
        $(dry_run: $dry_run:literal,)?
        action: $action:path
    ) => {
        Route {
            method: Method::$method,
            path: $path,
            name: $name,
            namespace: "users",
            sdk_method: $sdk,
            scopes: $scopes,
            event: None $(.or(Some($event)))?,
            audit: None $(.or($audit))?,
            groups: GROUPS,
            labels: Labels { $(dry_run: $dry_run,)? ..Labels::NONE },
            action: action!($action),
        }
    };
}

impl Module for Users {
    fn name(&self) -> &'static str {
        "users"
    }

    fn routes(&self) -> Vec<Route> {
        use http::*;
        vec![
            // Users
            route!(
                POST "/v1/users",
                name: "createUser",
                sdk: "create",
                scopes: WRITE,
                audit: audit("user.create", "user/{response.$id}"),
                dry_run: true,
                action: users::create
            ),
            route!(
                POST "/v1/users/argon2",
                name: "createArgon2User",
                sdk: "createArgon2User",
                scopes: WRITE,
                audit: audit("user.create", "user/{response.$id}"),
                dry_run: true,
                action: hashes::argon2
            ),
            route!(
                POST "/v1/users/bcrypt",
                name: "createBcryptUser",
                sdk: "createBcryptUser",
                scopes: WRITE,
                audit: audit("user.create", "user/{response.$id}"),
                dry_run: true,
                action: hashes::bcrypt
            ),
            route!(
                POST "/v1/users/md5",
                name: "createMD5User",
                sdk: "createMD5User",
                scopes: WRITE,
                audit: audit("user.create", "user/{response.$id}"),
                dry_run: true,
                action: hashes::md5
            ),
            route!(
                POST "/v1/users/sha",
                name: "createSHAUser",
                sdk: "createSHAUser",
                scopes: WRITE,
                audit: audit("user.create", "user/{response.$id}"),
                dry_run: true,
                action: hashes::sha
            ),
            route!(
                POST "/v1/users/phpass",
                name: "createPHPassUser",
                sdk: "createPHPassUser",
                scopes: WRITE,
                audit: audit("user.create", "user/{response.$id}"),
                dry_run: true,
                action: hashes::phpass
            ),
            route!(
                POST "/v1/users/scrypt",
                name: "createScryptUser",
                sdk: "createScryptUser",
                scopes: WRITE,
                audit: audit("user.create", "user/{response.$id}"),
                dry_run: true,
                action: hashes::scrypt
            ),
            route!(
                POST "/v1/users/scrypt-modified",
                name: "createScryptModifiedUser",
                sdk: "createScryptModifiedUser",
                scopes: WRITE,
                audit: audit("user.create", "user/{response.$id}"),
                dry_run: true,
                action: hashes::scrypt_modified
            ),
            route!(
                GET "/v1/users",
                name: "listUsers",
                sdk: "list",
                scopes: READ,
                action: users::list
            ),
            route!(
                GET "/v1/users/:userId",
                name: "getUser",
                sdk: "get",
                scopes: READ,
                action: users::get
            ),
            route!(
                DELETE "/v1/users/:userId",
                name: "deleteUser",
                sdk: "delete",
                scopes: WRITE,
                event: "users.[userId].delete",
                audit: audit("user.delete", "user/{request.userId}"),
                dry_run: true,
                action: users::delete
            ),
            // Attributes
            route!(
                PATCH "/v1/users/:userId/status",
                name: "updateUserStatus",
                sdk: "updateStatus",
                scopes: WRITE,
                event: "users.[userId].update.status",
                audit: audit("user.update", "user/{response.$id}"),
                dry_run: true,
                action: attributes::status
            ),
            route!(
                PUT "/v1/users/:userId/labels",
                name: "updateUserLabels",
                sdk: "updateLabels",
                scopes: WRITE,
                event: "users.[userId].update.labels",
                audit: audit("user.update", "user/{response.$id}"),
                dry_run: true,
                action: attributes::labels
            ),
            route!(
                PATCH "/v1/users/:userId/impersonator",
                name: "updateUserImpersonator",
                sdk: "updateImpersonator",
                scopes: WRITE,
                event: "users.[userId].update.impersonator",
                audit: audit("user.update", "user/{response.$id}"),
                dry_run: true,
                action: attributes::impersonator
            ),
            route!(
                PATCH "/v1/users/:userId/name",
                name: "updateUserName",
                sdk: "updateName",
                scopes: WRITE,
                event: "users.[userId].update.name",
                audit: audit("user.update", "user/{response.$id}"),
                dry_run: true,
                action: attributes::name
            ),
            route!(
                PATCH "/v1/users/:userId/password",
                name: "updateUserPassword",
                sdk: "updatePassword",
                scopes: WRITE,
                event: "users.[userId].update.password",
                audit: audit("user.update", "user/{response.$id}"),
                dry_run: true,
                action: attributes::password
            ),
            route!(
                PATCH "/v1/users/:userId/email",
                name: "updateUserEmail",
                sdk: "updateEmail",
                scopes: WRITE,
                event: "users.[userId].update.email",
                audit: audit("user.update", "user/{response.$id}"),
                dry_run: true,
                action: attributes::email
            ),
            route!(
                PATCH "/v1/users/:userId/phone",
                name: "updateUserPhone",
                sdk: "updatePhone",
                scopes: WRITE,
                event: "users.[userId].update.phone",
                audit: audit("user.update", "user/{response.$id}"),
                dry_run: true,
                action: attributes::phone
            ),
            route!(
                PATCH "/v1/users/:userId/verification",
                name: "updateUserEmailVerification",
                sdk: "updateEmailVerification",
                scopes: WRITE,
                event: "users.[userId].update.verification",
                audit: audit("verification.update", "user/{request.userId}"),
                dry_run: true,
                action: attributes::email_verification
            ),
            route!(
                PATCH "/v1/users/:userId/verification/phone",
                name: "updateUserPhoneVerification",
                sdk: "updatePhoneVerification",
                scopes: WRITE,
                event: "users.[userId].update.verification",
                audit: audit("verification.update", "user/{response.$id}"),
                dry_run: true,
                action: attributes::phone_verification
            ),
            route!(
                PATCH "/v1/users/:userId/mfa",
                name: "updateUserMFA",
                sdk: "updateMFA",
                scopes: WRITE,
                event: "users.[userId].update.mfa",
                audit: audit("user.update", "user/{response.$id}"),
                dry_run: true,
                action: mfa::update
            ),
            // Preferences
            route!(
                GET "/v1/users/:userId/prefs",
                name: "getUserPrefs",
                sdk: "getPrefs",
                scopes: READ,
                action: prefs::get
            ),
            route!(
                PATCH "/v1/users/:userId/prefs",
                name: "updateUserPrefs",
                sdk: "updatePrefs",
                scopes: WRITE,
                event: "users.[userId].update.prefs",
                dry_run: true,
                action: prefs::update
            ),
            // Targets
            route!(
                POST "/v1/users/:userId/targets",
                name: "createUserTarget",
                sdk: "createTarget",
                scopes: WRITE,
                event: "users.[userId].targets.[targetId].create",
                audit: audit("target.create", "target/response.$id"),
                dry_run: true,
                action: targets::create
            ),
            route!(
                GET "/v1/users/:userId/targets",
                name: "listUserTargets",
                sdk: "listTargets",
                scopes: READ,
                action: targets::list
            ),
            route!(
                GET "/v1/users/:userId/targets/:targetId",
                name: "getUserTarget",
                sdk: "getTarget",
                scopes: READ,
                action: targets::get
            ),
            route!(
                PATCH "/v1/users/:userId/targets/:targetId",
                name: "updateUserTarget",
                sdk: "updateTarget",
                scopes: WRITE,
                event: "users.[userId].targets.[targetId].update",
                audit: audit("target.update", "target/{response.$id}"),
                dry_run: true,
                action: targets::update
            ),
            route!(
                DELETE "/v1/users/:userId/targets/:targetId",
                name: "deleteUserTarget",
                sdk: "deleteTarget",
                scopes: WRITE,
                event: "users.[userId].targets.[targetId].delete",
                audit: audit("target.delete", "target/{request.$targetId}"),
                dry_run: true,
                action: targets::delete
            ),
            // Sessions, tokens, JWTs
            route!(
                POST "/v1/users/:userId/sessions",
                name: "createUserSession",
                sdk: "createSession",
                scopes: &["users.write", "sessions.write"],
                event: "users.[userId].sessions.[sessionId].create",
                audit: audit("session.create", "user/{request.userId}"),
                dry_run: true,
                action: sessions::create
            ),
            route!(
                GET "/v1/users/:userId/sessions",
                name: "listUserSessions",
                sdk: "listSessions",
                scopes: &["users.read", "sessions.read"],
                action: sessions::list
            ),
            route!(
                DELETE "/v1/users/:userId/sessions/:sessionId",
                name: "deleteUserSession",
                sdk: "deleteSession",
                scopes: &["users.write", "sessions.write"],
                event: "users.[userId].sessions.[sessionId].delete",
                audit: audit("session.delete", "user/{request.userId}"),
                dry_run: true,
                action: sessions::delete
            ),
            route!(
                DELETE "/v1/users/:userId/sessions",
                name: "deleteUserSessions",
                sdk: "deleteSessions",
                scopes: &["users.write", "sessions.write"],
                event: "users.[userId].sessions.delete",
                audit: audit("session.delete", "user/{user.$id}"),
                dry_run: true,
                action: sessions::delete_all
            ),
            route!(
                POST "/v1/users/:userId/tokens",
                name: "createUserToken",
                sdk: "createToken",
                scopes: WRITE,
                event: "users.[userId].tokens.[tokenId].create",
                audit: audit("tokens.create", "user/{request.userId}"),
                dry_run: true,
                action: sessions::token
            ),
            route!(
                POST "/v1/users/:userId/jwts",
                name: "createUserJWT",
                sdk: "createJWT",
                scopes: WRITE,
                dry_run: true,
                action: sessions::jwt
            ),
            // Memberships and identities
            route!(
                GET "/v1/users/:userId/memberships",
                name: "listUserMemberships",
                sdk: "listMemberships",
                scopes: READ,
                action: memberships::list
            ),
            route!(
                GET "/v1/users/identities",
                name: "listIdentities",
                sdk: "listIdentities",
                scopes: READ,
                action: identities::list
            ),
            route!(
                DELETE "/v1/users/identities/:identityId",
                name: "deleteIdentity",
                sdk: "deleteIdentity",
                scopes: WRITE,
                event: "users.[userId].identities.[identityId].delete",
                audit: audit("identity.delete", "identity/{request.$identityId}"),
                dry_run: true,
                action: identities::delete
            ),
            // MFA
            route!(
                GET "/v1/users/:userId/mfa/factors",
                name: "listUserMFAFactors",
                sdk: "listMFAFactors",
                scopes: READ,
                action: mfa::factors
            ),
            route!(
                GET "/v1/users/:userId/mfa/challenges/:challengeId",
                name: "getUserMFAChallenge",
                sdk: "getMFAChallenge",
                scopes: READ,
                action: mfa::challenge
            ),
            route!(
                GET "/v1/users/:userId/mfa/recovery-codes",
                name: "getUserMFARecoveryCodes",
                sdk: "getMFARecoveryCodes",
                scopes: WRITE,
                action: mfa::get_recovery_codes
            ),
            route!(
                PATCH "/v1/users/:userId/mfa/recovery-codes",
                name: "createUserMFARecoveryCodes",
                sdk: "createMFARecoveryCodes",
                scopes: WRITE,
                event: "users.[userId].create.mfa.recovery-codes",
                audit: audit("user.update", "user/{response.$id}"),
                dry_run: true,
                action: mfa::create_recovery_codes
            ),
            route!(
                PUT "/v1/users/:userId/mfa/recovery-codes",
                name: "updateUserMFARecoveryCodes",
                sdk: "updateMFARecoveryCodes",
                scopes: WRITE,
                event: "users.[userId].update.mfa.recovery-codes",
                audit: audit("user.update", "user/{response.$id}"),
                dry_run: true,
                action: mfa::update_recovery_codes
            ),
            route!(
                DELETE "/v1/users/:userId/mfa/authenticators/:type",
                name: "deleteUserMFAAuthenticator",
                sdk: "deleteMFAAuthenticator",
                scopes: WRITE,
                event: "users.[userId].delete.mfa",
                audit: audit("user.update", "user/{request.userId}"),
                dry_run: true,
                action: mfa::delete_authenticator
            ),
            // Passkeys
            route!(
                GET "/v1/users/:userId/passkeys",
                name: "listUserPasskeys",
                sdk: "listPasskeys",
                scopes: READ,
                action: passkeys::list
            ),
            route!(
                GET "/v1/users/:userId/passkeys/:passkeyId",
                name: "getUserPasskey",
                sdk: "getPasskey",
                scopes: READ,
                action: passkeys::get
            ),
            route!(
                PATCH "/v1/users/:userId/passkeys/:passkeyId",
                name: "updateUserPasskey",
                sdk: "updatePasskey",
                scopes: WRITE,
                audit: audit("passkey.update", "user/{request.userId}"),
                dry_run: true,
                action: passkeys::update
            ),
            route!(
                DELETE "/v1/users/:userId/passkeys/:passkeyId",
                name: "deleteUserPasskey",
                sdk: "deletePasskey",
                scopes: WRITE,
                audit: audit("passkey.delete", "user/{request.userId}"),
                dry_run: true,
                action: passkeys::delete
            ),
        ]
    }
}
