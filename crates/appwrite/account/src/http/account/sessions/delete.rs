//! `DELETE /v1/account/sessions/:sessionId`: `Modules/Account/Http/Account/Sessions/Delete.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::auth;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{Context, Impersonation, Labels, Route};
use appwrite_core::response::{SESSION_SENSITIVE, SessionModel};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::sessions::targets_message;
use crate::{ACCOUNT, GROUPS_MFA, SESSION_DELETE_LIMITS, audit};

// An impersonator ends their own session.
pub const ROUTE: Route = route!(
    DELETE "/v1/account/sessions/:sessionId",
    name: "deleteSession",
    sdk: "deleteSession",
    scopes: ACCOUNT,
    event: "users.[userId].sessions.[sessionId].delete",
    audit: audit("session.delete", "user/{user.$id}"),
    groups: GROUPS_MFA,
    labels: Labels { abuse: SESSION_DELETE_LIMITS, impersonation: Some(Impersonation::Allow), ..Labels::NONE },
    dry_run: true,
    action: action
);

/// `DELETE /v1/account/sessions/:sessionId`: a session of the caller's,
/// `current` being the one the request runs on. The device it was active on
/// is left with no active session, and the session cookies are deleted when
/// the request carries this session's secret.
pub async fn action(context: &mut Context) -> Result<Response> {
    let session_id = match context.optional_str("sessionId", "current", &uid())? {
        Some(id) if id == "current" => context.session.as_ref().map(|current| current.id.clone()),
        id => id,
    };
    let Some(user) = context.user.clone() else {
        return Err(Error::new(ErrorType::UserSessionNotFound));
    };
    let Some(session) = user.sessions.iter().find(|session| Some(&session.id) == session_id.as_ref()) else {
        return Err(Error::new(ErrorType::UserSessionNotFound));
    };
    let db = context.db()?;
    db.delete_document("sessions", &session.id).await?;

    let device_id = session.document.string_or_empty("deviceId");
    if !device_id.is_empty() && device_id != "0" {
        let cleared = async {
            let device = db.get_document("devices", &device_id, Vec::new(), false).await?;
            if !device.is_empty() && device.string("activeSessionId").as_deref() == Some(session.id.as_str()) {
                let mut updates = Document::default();
                updates.put("activeSessionId", Value::from(""));
                updates.put("activeSessionInternalId", Value::from(""));
                db.update_document("devices", &device_id, updates).await?;
            }
            Ok::<_, utopia_database::Error>(())
        };
        db.authorization().skip(cleared).await?;
    }

    let current = context.session.as_ref().is_some_and(|current| current.id == session.id);
    let country = match current {
        true => context.country_name(session.country_code.as_deref().unwrap_or("")),
        false => String::new(),
    };
    let mut response = context.no_content();
    if session.secret.as_deref().is_some_and(|stored| auth::token_verify(&context.store.secret, stored)) {
        context.clear_fallback_cookies(&mut response);
        context.clear_session_cookies(&mut response);
    }
    db.purge_cached_document("users", &user.id).await?;
    context.mqtt_revoke(&user.id).await;

    context.event_param("userId", user.id.clone());
    context.event_param("sessionId", session.id.clone());
    let payload = SessionModel {
        session,
        user_name: user.name.as_deref().unwrap_or(""),
        country_name: &country,
        current,
        secret: None,
        render: context.render(),
        attributes: context.state.hooks.session_attributes(context),
    };
    context.event_payload_sensitive(&payload, SESSION_SENSITIVE);
    let message = targets_message(context, session);
    context.events.deletes.push(message);
    Ok(response)
}
