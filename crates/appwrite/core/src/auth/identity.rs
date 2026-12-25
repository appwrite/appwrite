//! Who a request's credentials name: the session it carries, a JWT's user, an account API key's
//! user and the user an impersonator names, and what that user may do in a project (PHP: the
//! `store`, `user` and `targetUser` resources of `app/init/resources/request.php` and of
//! `app/init/realtime/connection.php`, and the auth hook of `app/controllers/shared/api.php`).
//!
//! Each piece takes the request's parts and the database the users are in, so the API's hooks
//! and a server without routes resolve the same credentials the same way. Which credentials may
//! be combined, the order of the checks and the roles a caller ends up with are the caller's.

use serde_json::Value;
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Query};
use utopia_http::Request;

use crate::Result;
use crate::auth::{self, jwt};
use crate::database::documents::{self, Session, User};
use crate::database::project::{self, Key};
use crate::error::{Error, ErrorType};

/// The `id` and `secret` of a session store (`Utopia\Auth\Store::decode()`),
/// empty when missing.
pub fn session_store(data: &str) -> (String, String) {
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
    /// The `sessionId` claim, empty when the token is bound to no session.
    pub session: String,
    /// The `exp` claim.
    pub expire: Option<i64>,
}

/// The user `token` names in `users`, when it is signed by one of `keys` and bound to
/// `project`.
///
/// Every project shares the signing key, and a user ID can be chosen at signup, so a token is
/// only good for the project that minted it. One minted before the `projectId` claim existed is
/// accepted only when bound to a session. An unbound token names nobody rather than failing.
/// Whether the session it names still stands is the caller's check.
pub async fn token_user(keys: &[String], token: &str, project: &str, users: &Database) -> Result<Option<Token>> {
    let claims = jwt::decode_accepted(keys, token, TOKEN_AGE, 0)
        .map_err(|e| Error::with_message(ErrorType::UserJwtInvalid, format!("Failed to verify JWT. {e}")))?;
    let claim = |k: &str| claims.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let project_claim = claim("projectId");
    let session = claim("sessionId");
    let bound = if !project_claim.is_empty() { project_claim == project } else { !session.is_empty() };
    let user_id = claim("userId");
    if !bound || user_id.is_empty() {
        return Ok(None);
    }
    let Some(user) = documents::load_user(users, &user_id).await? else {
        return Ok(None);
    };
    Ok(Some(Token { user, session, expire: claims.get("exp").and_then(Value::as_i64) }))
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
