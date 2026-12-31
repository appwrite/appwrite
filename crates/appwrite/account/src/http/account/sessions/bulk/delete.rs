//! `DELETE /v1/account/sessions`: `Modules/Account/Http/Account/Sessions/Bulk/Delete.php`.

use utopia_http::Response;

use appwrite_core::auth;
use appwrite_core::database::documents::User;
use appwrite_core::database::reported;
use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::response::{SESSION_SENSITIVE, SessionModel};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::sessions::targets_message;
use crate::http::inputs::IncludeCurrent;
use crate::{ACCOUNT, SESSION_DELETE_LIMITS, audit};

params! { Params {
    current: param!("current", IncludeCurrent, "Delete the current session too. Use false to sign out of every other session while staying signed in on this one."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/account/sessions",
    name: "deleteSessions",
    sdk: "deleteSessions",
    scopes: ACCOUNT,
    event: "users.[userId].sessions.[sessionId].delete",
    audit: audit("session.delete", "user/{user.$id}"),
    labels: Labels { abuse: SESSION_DELETE_LIMITS, ..Labels::NONE },
    dry_run: true,
    summary: "Delete sessions",
    description: "/docs/references/account/delete-sessions.md",
    group: "sessions",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(204, "none")],
    serve: Rust(action)
);

/// `DELETE /v1/account/sessions`: every session of the caller's, or every
/// other one when `current` is false. The event is the deletion of the
/// session whose secret the request carries; without it there is none.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let current = params.current;
    let calling = context.session().map(|session| session.id.clone());
    if !current && calling.is_none() {
        return Err(Error::new(ErrorType::UserSessionNotFound));
    }
    // A caller who is no user (an API key) has no session to delete.
    let user = context.user().cloned().unwrap_or_default();
    let db = context.db()?;
    let mut response = context.no_content();
    let mut ended = None;
    context.commit();
    let deleted: Vec<_> =
        user.sessions.iter().filter(|session| current || Some(&session.id) != calling.as_ref()).collect();
    let ids: Vec<&str> = deleted.iter().map(|session| session.id.as_str()).collect();
    User::end_sessions(&db, &user.id, &ids).await?;
    for session in deleted {
        if current {
            context.clear_fallback_cookies(&mut response);
        }
        if session.secret.as_deref().is_some_and(|stored| auth::token_verify(&context.store().secret, stored)) {
            context.clear_session_cookies(&mut response);
            ended = Some(session);
            let country = context.country_name(session.country_code.as_deref().unwrap_or(""));
            let payload = SessionModel {
                session,
                user_name: user.name.as_deref().unwrap_or(""),
                country_name: &country,
                current: true,
                secret: None,
                render: context.render(),
                attributes: context.session_attributes(),
            };
            context.event_payload_sensitive(&payload, SESSION_SENSITIVE);
            let message = targets_message(context, session);
            context.events().deletes.push(message);
        }
    }
    reported(db.purge_cached_document("users", &user.id)).await?;
    context.mqtt_revoke(&user.id).await;

    match ended {
        Some(session) => {
            context.event_param("userId", user.id.clone());
            context.event_param("sessionId", session.id.clone());
        }
        // `$queueForEvents->reset()`.
        None => {
            context.events().event = Some(String::new());
            context.events().payload = None;
        }
    }
    Ok(response)
}
