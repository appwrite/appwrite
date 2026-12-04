//! The sessions of the account.

use utopia_http::Response;

use appwrite_core::database::documents::{Session, User};
use appwrite_core::platform::Context;
use appwrite_core::response::{SessionListModel, SessionModel};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

/// The sessions of the `targetUser` resource: the impersonated user's, else
/// the caller's (none for a caller who is no user).
fn sessions(context: &Context) -> (&[Session], &str) {
    match context.roles_user() {
        Some(User { sessions, name, .. }) => (sessions, name.as_deref().unwrap_or("")),
        None => (&[], ""),
    }
}

/// A session as the account presents it. While impersonating, the request
/// runs on the impersonator's session, so none of the target's is current.
fn model<'a>(
    context: &'a Context,
    session: &'a Session,
    user_name: &'a str,
    country_name: &'a str,
) -> SessionModel<'a> {
    SessionModel {
        session,
        user_name,
        country_name,
        current: context.session.as_ref().is_some_and(|current| current.id == session.id),
        secret: None,
        render: context.render(),
        attributes: context.state.hooks.session_attributes(context),
    }
}

/// `GET /v1/account/sessions`.
pub async fn list(context: &mut Context) -> Result<Response> {
    let include_total = context.optional_bool("total", true)?;
    let (sessions, user_name) = sessions(context);
    let countries: Vec<String> =
        sessions.iter().map(|s| context.country_name(s.country_code.as_deref().unwrap_or(""))).collect();
    let sessions: Vec<SessionModel<'_>> =
        sessions.iter().zip(&countries).map(|(session, country)| model(context, session, user_name, country)).collect();
    let total = if include_total { sessions.len() as i64 } else { 0 };
    Ok(context.ok(&SessionListModel { total, sessions }))
}

/// `GET /v1/account/sessions/:sessionId`.
pub async fn get(context: &mut Context) -> Result<Response> {
    let session_id = match context.optional_str("sessionId", "current", &uid())? {
        Some(id) if id == "current" => context.session.as_ref().map(|current| current.id.clone()),
        id => id,
    };
    let (sessions, user_name) = sessions(context);
    let Some(session) = sessions.iter().find(|session| Some(&session.id) == session_id.as_ref()) else {
        return Err(Error::new(ErrorType::UserSessionNotFound));
    };
    let country = context.country_name(session.country_code.as_deref().unwrap_or(""));
    Ok(context.ok(&model(context, session, user_name, &country)))
}
