//! Who a request's credentials name: the session it carries, a JWT's user, an account API key's
//! user and the user an impersonator names, and what that user may do in a project (PHP: the
//! `store`, `user` and `targetUser` resources of `app/init/resources/request.php` and of
//! `app/init/realtime/connection.php`, and the auth hook of `app/controllers/shared/api.php`).
//!
//! Each piece takes the request's parts and the database the users are in, so the API's hooks
//! and a server without routes resolve the same credentials the same way. Which credentials may
//! be combined, the order of the checks and the roles a caller ends up with are the caller's.

use serde_json::{Map, Value};
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Query};
use utopia_http::Request;

use crate::Result;
use crate::auth::{self, jwt, roles};
use crate::database::documents::{self, Session, User};
use crate::database::project::{self, Key, Project};
use crate::error::{Error, ErrorType};

/// The `id` and `secret` of a session store (`Utopia\Auth\Store::decode()`),
/// empty when missing.
pub(crate) fn session_store(data: &str) -> (String, String) {
    let mut store = utopia_auth::Store::new();
    store.decode(data.as_bytes());
    let field = |key: &[u8]| match store.property(key) {
        Some(php_std::Value::Str(s)) => String::from_utf8_lossy(s).into_owned(),
        Some(php_std::Value::Int(i)) => i.to_string(),
        Some(php_std::Value::Float(f)) => php_std::number::to_string(*f),
        _ => String::new(),
    };
    (field(b"id"), field(b"secret"))
}

/// The session `request` carries as `(id, secret)`: the `cookie_name` cookie (when `cookies`),
/// `X-Appwrite-Session`, then `X-Fallback-Cookies`; and whether neither of the first two had
/// one, so the fallback header was read.
pub fn session_in(request: &Request, cookie_name: &str, cookies: bool) -> ((String, String), bool) {
    let cookie = if cookies {
        request.cookie(cookie_name).or_else(|| request.cookie(&format!("{cookie_name}_legacy")))
    } else {
        None
    };
    let mut store = cookie.map(session_store).unwrap_or_default();
    if store.0.is_empty()
        && store.1.is_empty()
        && let Some(h) = request.header("x-appwrite-session")
    {
        store = session_store(h);
    }
    let fallback = store.0.is_empty() && store.1.is_empty();
    if fallback
        && let Some(raw) = request.header("x-fallback-cookies")
        && let Ok(Value::Object(map)) = serde_json::from_str::<Value>(raw)
        && let Some(Value::String(v)) = map.get(cookie_name)
    {
        store = session_store(v);
    }
    (store, fallback)
}

/// The user `id` of `users` and the session of theirs that `secret` opens, when it still stands
/// (`User::sessionVerify()`). `invalidated_at` is `auths.sessionsInvalidatedAt` of the project
/// whose users these are.
pub async fn session_user(
    users: &Database,
    id: &str,
    secret: &str,
    invalidated_at: Option<&str>,
) -> Result<Option<(User, Session)>> {
    if id.is_empty() {
        return Ok(None);
    }
    let Some(user) = documents::load_user(users, id).await? else {
        return Ok(None);
    };
    Ok(auth::session_verify(&user.sessions, secret, invalidated_at).map(|session| (user, session)))
}

/// How long a JWT is accepted after it was issued (`SigningKey::decode()`'s `$maxAge`).
const TOKEN_AGE: i64 = 3600;

/// The user a verified JWT names.
pub struct Token {
    pub user: User,
    /// The session the token is bound to, `None` when it is bound to none.
    pub session: Option<Session>,
    /// The `exp` claim.
    pub expire: Option<i64>,
}

/// The user `token` names in `users`, when it is signed by one of `keys`, bound to `project`
/// and, if it names a session, that session still stands. `invalidated_at` is
/// `auths.sessionsInvalidatedAt` of the project whose users these are.
///
/// Every project shares the signing key, and a user ID can be chosen at signup, so a token is
/// only good for the project that minted it. One minted before the `projectId` claim existed is
/// accepted only when bound to a session. An unbound token, and one whose session has ended,
/// name nobody rather than failing.
pub async fn token_user(
    keys: &[String],
    token: &str,
    project: &str,
    users: &Database,
    invalidated_at: Option<&str>,
) -> Result<Option<Token>> {
    let claims = jwt::decode_accepted(keys, token, TOKEN_AGE, 0)
        .map_err(|e| Error::with_message(ErrorType::UserJwtInvalid, format!("Failed to verify JWT. {e}")))?;
    let Some((user_id, session_id)) = named(&claims, project) else {
        return Ok(None);
    };
    let Some(user) = documents::load_user(users, &user_id).await? else {
        return Ok(None);
    };
    let Some(session) = token_session(&user, &session_id, invalidated_at) else {
        return Ok(None);
    };
    Ok(Some(Token { user, session, expire: claims.get("exp").and_then(Value::as_i64) }))
}

/// The user and the session (empty when none) a token's claims name, when they bind it to
/// `project`: by its `projectId` claim, else by naming a session.
fn named(claims: &Map<String, Value>, project: &str) -> Option<(String, String)> {
    let claim = |k: &str| claims.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let project_claim = claim("projectId");
    let session = claim("sessionId");
    let bound = if !project_claim.is_empty() { project_claim == project } else { !session.is_empty() };
    let user = claim("userId");
    (bound && !user.is_empty()).then_some((user, session))
}

/// The session `id` of `user` a token is bound to: `Some(None)` when it names none, and `None`
/// when the one it names no longer stands (`User::sessionActive()`).
fn token_session(user: &User, id: &str, invalidated_at: Option<&str>) -> Option<Option<Session>> {
    if id.is_empty() {
        return Some(None);
    }
    if !auth::session_active(user, id, invalidated_at) {
        return None;
    }
    Some(user.sessions.matching(|session| session.id() == id).next())
}

/// The console user `user_id` and its keys, when `key` is one of them (PHP: "Account based on
/// account API key"). An expired key fails.
pub async fn key_user(platform: &Database, user_id: &str, key: &str) -> Result<Option<(User, Vec<Key>)>> {
    let authorization = platform.authorization();
    let Some(user) = authorization.skip(documents::load_user(platform, user_id)).await? else {
        return Ok(None);
    };
    let keys = project::owned_keys(platform, "users", &user.sequence.to_string()).await?;
    let Some(stored) = keys.iter().find(|k| auth::hash_equals(&k.secret, key)) else {
        return Ok(None);
    };
    if stored.expire.is_some_and(|e| e < Timestamp::now()) {
        return Err(Error::new(ErrorType::AccountKeyExpired));
    }
    Ok(Some((user, keys)))
}

/// The user an impersonator names (the `targetUser` resource): by id,
/// else by email (lower-cased), else by phone; with authorization skipped.
pub async fn impersonated(db: &Database, id: &str, email: &str, phone: &str) -> Result<Option<User>> {
    let authorization = db.authorization();
    let document = if !id.is_empty() {
        authorization.skip(db.get_document("users", id, Vec::new(), false)).await?
    } else if !email.is_empty() {
        let email = email.to_lowercase();
        authorization.skip(db.find_one("users", vec![Query::equal("email", [email.as_str()])])).await?
    } else if !phone.is_empty() {
        authorization.skip(db.find_one("users", vec![Query::equal("phone", [phone])])).await?
    } else {
        Document::default()
    };
    Ok(if document.is_empty() { None } else { Some(User::from(&document)) })
}

/// The roles of `user`'s confirmed membership in the team `team` (`User::getMembershipRoles()`),
/// empty without one.
pub fn membership_roles(user: &User, team: &str) -> Vec<String> {
    user.memberships
        .iter()
        .find(|membership| membership.confirm == Some(true) && membership.team_id == team)
        .map(|membership| membership.roles.clone())
        .unwrap_or_default()
}

/// The roles a membership grants over its organization and, unless it is the
/// console, over a project of it, each with its scopes. Only a role that
/// exists and has scopes counts, and none of [`roles::RESERVED`].
pub fn granted(names: &[String], project_id: &str, scopes: impl Fn(&str) -> Vec<String>) -> Vec<(String, Vec<String>)> {
    let mut granted: Vec<(String, Vec<String>)> = Vec::new();
    for name in names {
        let role = if name.starts_with("project-") {
            // Role names carry no '-', so everything before the last '-'
            // must be exactly `project-{projectId}`: a prefix match would
            // leak a grant on project `app2` to project `app`.
            match name.rsplit_once('-') {
                Some((project, role))
                    if !project_id.is_empty()
                        && project_id != Project::CONSOLE
                        && project.strip_prefix("project-") == Some(project_id) =>
                {
                    role
                }
                _ => continue,
            }
        } else {
            name.as_str()
        };
        if roles::RESERVED.contains(&role) || granted.iter().any(|(known, _)| known == role) {
            continue;
        }
        let scopes = scopes(role);
        if !scopes.is_empty() {
            granted.push((role.to_owned(), scopes));
        }
    }
    granted
}

/// Whether one of `roles` may read the project's document: what an admin request needs of a
/// project that is not the console.
pub fn reads(project: &Project, roles: &[String]) -> bool {
    project.read_roles().iter().any(|role| roles.contains(role))
}

/// Refuses a user who is blocked or has to reset the password first.
pub fn standing(user: &User) -> Result<()> {
    if user.status == Some(false) {
        return Err(Error::new(ErrorType::UserBlocked));
    }
    if user.reset == Some(true) {
        return Err(Error::new(ErrorType::UserPasswordResetRequired));
    }
    Ok(())
}

/// Whether `session` has passed fewer factors than `user` has to (`User::sessionFactorsMet()`,
/// negated). Without a session nothing is owed.
pub fn factors_owed(user: &User, session: Option<&Session>) -> bool {
    session.is_some_and(|session| session.factors.len() < user.minimum_factors())
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use utopia_database::Document;

    use super::*;
    use crate::database::documents::Sessions;

    fn user(session: &str, created: &str, expire: &str) -> User {
        let mut document = Document::default();
        document.put("$id", utopia_database::Value::from(session));
        document.put("$createdAt", utopia_database::Value::from(created));
        document.put("provider", utopia_database::Value::from("email"));
        document.put("expire", utopia_database::Value::from(expire));
        User { sessions: Sessions::from(vec![Session::from(&document)]), ..User::default() }
    }

    #[test]
    fn a_token_names_a_user_only_when_bound_and_its_session_stands() {
        let claims = |value: Value| match value {
            Value::Object(claims) => claims,
            _ => unreachable!(),
        };
        let bound = claims(json!({ "userId": "u1", "sessionId": "s1", "projectId": "p1" }));
        assert_eq!(named(&bound, "p1"), Some(("u1".to_owned(), "s1".to_owned())));
        assert_eq!(named(&bound, "p2"), None);
        let project_only = claims(json!({ "userId": "u1", "projectId": "p1" }));
        assert_eq!(named(&project_only, "p1"), Some(("u1".to_owned(), String::new())));
        let session_only = claims(json!({ "userId": "u1", "sessionId": "s1" }));
        assert_eq!(named(&session_only, "p2"), Some(("u1".to_owned(), "s1".to_owned())));
        assert_eq!(named(&claims(json!({ "userId": "u1" })), "p1"), None);
        assert_eq!(named(&claims(json!({ "sessionId": "s1", "projectId": "p1" })), "p1"), None);

        const CREATED: &str = "2026-01-01T00:00:00.000+00:00";
        let standing = user("s1", CREATED, "2099-01-01T00:00:00.000+00:00");
        let kept = token_session(&standing, "s1", None).expect("stands");
        assert_eq!(kept.map(|session| session.id), Some("s1".to_owned()));
        assert!(token_session(&standing, "", None).expect("bound to no session").is_none());
        assert!(token_session(&standing, "s2", None).is_none());
        assert!(token_session(&standing, "s1", Some("2026-06-01T00:00:00.000+00:00")).is_none());
        assert!(token_session(&standing, "s1", Some("2025-12-31T23:59:59.999+00:00")).is_some());
        let ended = user("s1", CREATED, "2026-02-01T00:00:00.000+00:00");
        assert!(token_session(&ended, "s1", None).is_none());
    }

    fn names(membership: &[&str], project_id: &str) -> Vec<String> {
        let membership: Vec<String> = membership.iter().map(|name| (*name).to_owned()).collect();
        let scopes = |role: &str| match role {
            roles::OAUTH2_CLIENT => vec!["global".to_owned()],
            _ => roles::scopes(role).into_iter().map(str::to_owned).collect(),
        };
        granted(&membership, project_id, scopes).into_iter().map(|(name, _)| name).collect()
    }

    #[test]
    fn a_membership_grants_only_organization_roles() {
        assert_eq!(names(&["owner", "developer", "admin", "owner"], "app"), ["owner", "developer", "admin"]);
        for name in ["users", "guests", "keys", "oauth2_client", "system", "custom", ""] {
            assert!(names(&[name], "app").is_empty(), "{name}");
            assert!(names(&[&format!("project-app-{name}")], "app").is_empty(), "project-app-{name}");
        }
    }

    #[test]
    fn a_project_role_counts_for_its_project_only() {
        assert_eq!(names(&["project-app-developer"], "app"), ["developer"]);
        assert!(names(&["project-app2-developer", "project-developer"], "app").is_empty());
        assert!(names(&["project-console-owner"], "console").is_empty());
    }

    #[test]
    fn an_empty_id_refuses_every_project_name() {
        for name in ["Owner", " owner", "0"] {
            assert!(names(&[name], "app").is_empty(), "{name}");
        }
        assert!(names(&["project--owner"], "").is_empty());
        assert_eq!(names(&["project-a-b-owner"], "a-b"), ["owner"]);
        assert!(names(&["project-a-b-owner"], "a").is_empty());
    }
}
