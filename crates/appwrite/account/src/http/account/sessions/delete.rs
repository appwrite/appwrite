//! `DELETE /v1/account/sessions/:sessionId`: `Modules/Account/Http/Account/Sessions/Delete.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::auth;
use appwrite_core::database::documents::{Attributes, User};
use appwrite_core::database::reported;
use appwrite_core::params;
use appwrite_core::platform::params::CurrentUid;
use appwrite_core::platform::{ActionContext, Impersonation, Labels, Route};
use appwrite_core::response::{SESSION_SENSITIVE, SessionModel};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::sessions::targets_message;
use crate::{ACCOUNT, GROUPS_MFA, SESSION_DELETE_LIMITS, audit};

// An impersonator ends their own session.
params! { Params {
    session_id: param!("sessionId", CurrentUid, "Session ID. Use the string 'current' to delete the current device session."),
} }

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
    summary: "Delete session",
    description: "/docs/references/account/delete-session.md",
    group: "sessions",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(204, "none")],
    serve: Rust(action)
);

/// `DELETE /v1/account/sessions/:sessionId`: a session of the caller's,
/// `current` being the one the request runs on. The device it was active on
/// is left with no active session, and the session cookies are deleted when
/// the request carries this session's secret.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    context.request_timestamp()?;
    let session_id = match params.session_id {
        Some(id) if id == "current" => context.session().map(|current| current.id.clone()),
        id => id,
    };
    let Some(user) = context.user().cloned() else {
        return Err(Error::new(ErrorType::UserSessionNotFound));
    };
    let Some(session) = user.sessions.iter().find(|session| Some(&session.id) == session_id.as_ref()) else {
        return Err(Error::new(ErrorType::UserSessionNotFound));
    };
    let db = context.db()?;
    context.commit();
    let device_id = session.document.string_or_empty("deviceId");
    let unchecked = db.authorization();
    Box::pin(db.with_transaction(|| {
        let (db, unchecked, device_id) = (db.clone(), unchecked.clone(), device_id.clone());
        let (user_id, session_id) = (user.id.clone(), session.id.clone());
        async move {
            if !device_id.is_empty() && device_id != "0" {
                let cleared = async {
                    let device = db.get_document("devices", &device_id, Vec::new(), false).await?;
                    if !device.is_empty() && device.string("activeSessionId").as_deref() == Some(session_id.as_str()) {
                        let mut updates = Document::default();
                        updates.put("activeSessionId", Value::from(""));
                        updates.put("activeSessionInternalId", Value::from(""));
                        db.update_document("devices", &device_id, updates).await?;
                    }
                    Ok::<_, utopia_database::Error>(())
                };
                unchecked.skip(cleared).await?;
            }
            User::end_sessions(&db, &user_id, &[&session_id]).await
        }
    }))
    .await?;

    let current = context.session().is_some_and(|current| current.id == session.id);
    let country = match current {
        true => context.country_name(session.country_code.as_deref().unwrap_or("")),
        false => String::new(),
    };
    let mut response = context.no_content();
    if session.secret.as_deref().is_some_and(|stored| auth::token_verify(&context.store().secret, stored)) {
        context.clear_fallback_cookies(&mut response);
        context.clear_session_cookies(&mut response);
    }
    reported(db.purge_cached_document("users", &user.id)).await?;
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
        attributes: context.session_attributes(),
    };
    context.event_payload_sensitive(&payload, SESSION_SENSITIVE);
    let message = targets_message(context, session);
    context.events().deletes.push(message);
    Ok(response)
}
