//! `DELETE /v1/account/sessions`: `Modules/Account/Http/Account/Sessions/Bulk/Delete.php`.

use php_std::value as php;
use serde_json::json;
use utopia_http::Response;
use utopia_validators::object::Boolean;

use appwrite_core::auth;
use appwrite_core::platform::{Context, Labels, Route};
use appwrite_core::response::{SESSION_SENSITIVE, SessionModel};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::sessions::targets_message;
use crate::{ACCOUNT, SESSION_DELETE_LIMITS, audit};

pub const ROUTE: Route = route!(
    DELETE "/v1/account/sessions",
    name: "deleteSessions",
    sdk: "deleteSessions",
    scopes: ACCOUNT,
    event: "users.[userId].sessions.[sessionId].delete",
    audit: audit("session.delete", "user/{user.$id}"),
    labels: Labels { abuse: SESSION_DELETE_LIMITS, ..Labels::NONE },
    dry_run: true,
    action: action
);

/// `DELETE /v1/account/sessions`: every session of the caller's, or every
/// other one when `current` is false. The event is the deletion of the
/// session whose secret the request carries; without it there is none.
pub async fn action(context: &mut Context) -> Result<Response> {
    let current = php::truthy(&context.optional("current", json!(true), &Boolean::STRICT)?);
    let calling = context.session.as_ref().map(|session| session.id.clone());
    if !current && calling.is_none() {
        return Err(Error::new(ErrorType::UserSessionNotFound));
    }
    // A caller who is no user (an API key) has no session to delete.
    let user = context.user.clone().unwrap_or_default();
    let db = context.db()?;
    let mut response = context.no_content();
    let mut ended = None;
    for session in &user.sessions {
        if !current && Some(&session.id) == calling.as_ref() {
            continue;
        }
        db.delete_document("sessions", &session.id).await?;
        if current {
            context.clear_fallback_cookies(&mut response);
        }
        if session.secret.as_deref().is_some_and(|stored| auth::token_verify(&context.store.secret, stored)) {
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
                attributes: context.state.hooks.session_attributes(context),
            };
            context.event_payload_sensitive(&payload, SESSION_SENSITIVE);
            let message = targets_message(context, session);
            context.events.deletes.push(message);
        }
    }
    db.purge_cached_document("users", &user.id).await?;
    context.mqtt_revoke(&user.id).await;

    match ended {
        Some(session) => {
            context.event_param("userId", user.id.clone());
            context.event_param("sessionId", session.id.clone());
        }
        // `$queueForEvents->reset()`.
        None => {
            context.events.event = Some(String::new());
            context.events.payload = None;
        }
    }
    Ok(response)
}
