//! The `user` resource (PHP: `app/init/resources/request.php`,
//! `$context->set('user'`; hooks.json `resource-user`): the session's user
//! (cookie, `X-Appwrite-Session`, `X-Fallback-Cookies`), else a JWT's, and an
//! account API key's user.

use serde_json::Value;
use utopia_database::datetime::Timestamp;

use crate::Result;
use crate::auth;
use crate::database::project;
use crate::database::{Project, documents};
use crate::error::{Error, ErrorType};
use crate::platform::Credential;
use crate::platform::context::{Context, Mode, Store};

/// The `user` resource for the `api` group's init hooks.
pub(in crate::platform) async fn resolve(context: &mut Context) -> Result<()> {
    // A user resource that throws is not kept: PHP resolves it again for the
    // error hook and once more after it, each time sending its headers.
    if let Err(e) = load(context).await {
        session_from_request(context);
        session_from_request(context);
        return Err(e);
    }
    Ok(())
}

/// The `id` and `secret` of a session store (`Utopia\Auth\Store::decode()`),
/// empty when missing.
pub(in crate::platform) fn session_store(data: &str) -> (String, String) {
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

/// The name of the session cookie the request is read for: the served project's, the console's
/// in admin mode.
fn session_key(context: &Context) -> String {
    let hooks = &context.state.hooks;
    if context.mode == Mode::Admin {
        hooks.project_names(&context.state.projects.console()).session
    } else {
        hooks.project_names(&context.project).session
    }
}

/// The session the request carries (cookie, `X-Appwrite-Session`, then
/// `X-Fallback-Cookies`) as `(id, secret)`, adding the `X-Debug-Fallback`
/// headers PHP's user resource adds.
pub(in crate::platform) fn session_from_request(context: &mut Context) -> (String, String) {
    let cookie_name = session_key(context);
    let cookies = context.state.hooks.session_cookie(context);
    let (store, fallback) = session_in(&context.request, &cookie_name, cookies);
    context.response_headers.push(("x-debug-fallback", "false".to_owned()));
    if fallback {
        context.response_headers.push(("x-debug-fallback", "true".to_owned()));
    }
    store
}

/// The session `request` carries as `(id, secret)`: the `cookie_name` cookie (when `cookies`),
/// `X-Appwrite-Session`, then `X-Fallback-Cookies`; and whether neither of the first two had
/// one, so the fallback header was read.
pub(in crate::platform) fn session_in(
    request: &utopia_http::Request,
    cookie_name: &str,
    cookies: bool,
) -> ((String, String), bool) {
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

async fn load(context: &mut Context) -> Result<()> {
    let state = context.state.clone();
    let store = session_from_request(context);
    let key = session_key(context);
    context.store = Store { key, id: store.0.clone(), secret: store.1.clone() };

    // An unknown project has no users (PHP: an empty `User`), but the
    // fallback headers above are already sent, and an account key still
    // names its user.
    if !context.project_found && context.mode != Mode::Admin {
        account_key_user(context).await?;
        return state.hooks.credentials(context, Credential::User).await;
    }
    let users_db = if context.mode == Mode::Admin || context.project.is_console() {
        context.platform_db()?
    } else {
        context.db()?
    };

    // `auths.sessionsInvalidatedAt` of the project whose users these are.
    let sessions_project = if context.mode == Mode::Admin { state.projects.console() } else { context.project.clone() };
    let invalidated_at = sessions_project.auth("sessionsInvalidatedAt").and_then(Value::as_str);

    if !store.0.is_empty()
        && let Some(user) = documents::load_user(&users_db, &store.0).await?
        && let Some(session) = auth::session_verify(&user.sessions, &store.1, invalidated_at)
    {
        context.session = Some(session);
        context.user = Some(user);
    }

    // JWT
    let jwt = context.request.header_or_empty("x-appwrite-jwt").to_owned();
    if !jwt.is_empty() && context.project_found {
        if context.user.is_some() {
            return Err(Error::new(ErrorType::UserJwtAndCookieSet));
        }
        let claims = auth::jwt::decode_accepted(&state.config.signing_keys, &jwt, 3600, 0)
            .map_err(|e| Error::with_message(ErrorType::UserJwtInvalid, format!("Failed to verify JWT. {e}")))?;
        let claim = |k: &str| claims.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let expected =
            if context.mode == Mode::Admin { Project::CONSOLE.to_owned() } else { context.project.id.clone() };
        let project_claim = claim("projectId");
        let session_id = claim("sessionId");
        let bound = if !project_claim.is_empty() { project_claim == expected } else { !session_id.is_empty() };
        let user_id = claim("userId");
        if bound
            && !user_id.is_empty()
            && let Some(user) = documents::load_user(&users_db, &user_id).await?
        {
            if !session_id.is_empty() && !auth::session_active(&user, &session_id, invalidated_at) {
                // Session gone: authenticate nobody.
            } else {
                context.session = user.sessions.matching(|s| s.id() == session_id).next();
                context.user = Some(user);
            }
        }
    }

    account_key_user(context).await?;
    state.hooks.credentials(context, Credential::User).await?;

    super::impersonation::resolve(context, &users_db).await?;
    Ok(())
}

/// The account API key's user: with `X-Appwrite-User` and a key, the
/// console user of that ID when one of its keys is the key sent (an expired
/// one fails). Its keys are kept for `ApiKey::decode`.
///
/// PHP: the end of the `user` resource ("Account based on account API key").
async fn account_key_user(context: &mut Context) -> Result<()> {
    let key = context.request.header_or_empty("x-appwrite-key").to_owned();
    let user_id = context.request.header_or_empty("x-appwrite-user").to_owned();
    if user_id.is_empty() || key.is_empty() {
        return Ok(());
    }
    if context.user.is_some() {
        return Err(Error::new(ErrorType::UserApiKeyAndSessionSet));
    }
    let platform = context.platform_db()?;
    let authorization = platform.authorization();
    let Some(user) = authorization.skip(documents::load_user(&platform, &user_id)).await? else {
        return Ok(());
    };
    let keys = project::owned_keys(&platform, "users", &user.sequence.to_string()).await?;
    let Some(stored) = keys.iter().find(|k| auth::hash_equals(&k.secret, &key)) else {
        return Ok(());
    };
    if stored.expire.is_some_and(|e| e < Timestamp::now()) {
        return Err(Error::new(ErrorType::AccountKeyExpired));
    }
    context.user = Some(user);
    context.account_keys = keys;
    Ok(())
}
