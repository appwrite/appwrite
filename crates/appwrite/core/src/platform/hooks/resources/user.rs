//! The `user` resource (PHP: `app/init/resources/request.php`,
//! `$context->set('user'`; hooks.json `resource-user`): the session's user
//! (cookie, `X-Appwrite-Session`, `X-Fallback-Cookies`), else a JWT's, and an
//! account API key's user.

use serde_json::Value;

use crate::Result;
use crate::auth;
use crate::auth::identity;
pub(in crate::platform) use crate::auth::identity::{session_in, session_store};
use crate::database::Project;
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

    if let Some((user, session)) = identity::session_user(&users_db, &store.0, &store.1, invalidated_at).await? {
        context.session = Some(session);
        context.user = Some(user);
    }

    // JWT
    let jwt = context.request.header_or_empty("x-appwrite-jwt").to_owned();
    if !jwt.is_empty() && context.project_found {
        if context.user.is_some() {
            return Err(Error::new(ErrorType::UserJwtAndCookieSet));
        }
        let expected =
            if context.mode == Mode::Admin { Project::CONSOLE.to_owned() } else { context.project.id.clone() };
        if let Some(token) = identity::token_user(&state.config.signing_keys, &jwt, &expected, &users_db).await? {
            if !token.session.is_empty() && !auth::session_active(&token.user, &token.session, invalidated_at) {
                // Session gone: authenticate nobody.
            } else {
                context.session = token.user.sessions.matching(|s| s.id() == token.session).next();
                context.user = Some(token.user);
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
    let Some((user, keys)) = identity::key_user(&platform, &user_id, &key).await? else {
        return Ok(());
    };
    context.user = Some(user);
    context.account_keys = keys;
    Ok(())
}
