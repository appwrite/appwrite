//! `PATCH /v1/account/devices/:deviceId/session`: `Modules/Account/Http/Account/Devices/Sessions/Update.php`.

use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::auth::{self, proofs};
use appwrite_core::database::documents::{Attributes, Session, User};
use appwrite_core::database::reported;
use appwrite_core::platform::params::{CurrentUid, ProjectUid};
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Route};
use appwrite_core::response::{SESSION_SENSITIVE, SessionModel};
use appwrite_core::{Error, ErrorType, Result, params};

use crate::{SESSIONS_WRITE, audit};

params! { Params {
    device_id: param!("deviceId", CurrentUid, "Device ID. Use the string 'current' to reference the device of the current browser."),
    session_id: param!("sessionId", ProjectUid, "ID of the session, held by the device, to make active."),
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Ip], 100, 3600)];

pub const ROUTE: Route = route!(
    PATCH "/v1/account/devices/:deviceId/session",
    name: "updateDeviceSession",
    sdk: "updateDeviceSession",
    scopes: SESSIONS_WRITE,
    event: "users.[userId].sessions.[sessionId].update",
    audit: audit("device.session.update", "user/{response.userId}"),
    labels: Labels { abuse: LIMITS, admin_mode: true, ..Labels::NONE },
    dry_run: true,
    summary: "Update device session",
    description: "Switch the active account on an account switching device to one of the sessions it holds. The chosen session becomes active and its secret is written to the browser's session cookie, so subsequent requests authenticate as that account. Use the string 'current' to reference the current browser's device.\n\nSwitching rotates the chosen session's secret. Any other holder of that session, such as a copy kept elsewhere, stops working, so a session should not be shared across devices.",
    group: "devices",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "session")],
    serve: Rust(action)
);

/// Makes a session the browser's device holds the active one. Only the hash of its secret is
/// stored, so it gets a new secret for the cookie.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let device = context
        .auth_device()
        .await?
        .filter(|device| device.matches_id(params.device_id.as_deref()))
        .ok_or_else(|| Error::new(ErrorType::UserDeviceNotFound))?;
    let missing = || Error::new(ErrorType::UserDeviceSessionNotFound);
    // A device keeps the sessions that expired or that the project invalidated.
    let invalidated = context.project().auth("sessionsInvalidatedAt").and_then(serde_json::Value::as_str);
    let session = device
        .sessions
        .iter()
        .find(|session| session.id == params.session_id)
        .filter(|session| !auth::invalidated(session.created_at, invalidated))
        .filter(|session| session.expire.is_some_and(|expire| expire >= Timestamp::now()))
        .ok_or_else(missing)?;

    let db = context.db()?;
    let unchecked = db.authorization();
    let owner = unchecked.skip(db.get_document("users", &session.user_id, Vec::new(), false)).await?;
    if owner.is_empty() {
        return Err(missing());
    }
    if owner.boolean("status") == Some(false) {
        return Err(Error::new(ErrorType::UserBlocked));
    }

    let secret = proofs::session_secret();
    let mut updates = Document::default();
    updates.put("secret", Value::from(proofs::token_hash(&secret)?.as_str()));
    context.commit();
    // The cached user carries the session's old secret: it goes with the change, or neither does.
    let switching = Box::pin(db.with_transaction(|| {
        let (db, updates) = (db.clone(), updates.clone());
        let (session_id, user_id, device_id) = (session.id.clone(), session.user_id.clone(), device.id.clone());
        async move {
            let stored = db.update_document("sessions", &session_id, updates).await?;
            if stored.is_empty() {
                return Ok(stored);
            }
            let mut updates = Document::default();
            updates.put("activeSessionId", Value::from(stored.id()));
            updates.put("activeSessionInternalId", Value::from(stored.sequence_text().as_str()));
            db.update_document("devices", &device_id, updates).await?;
            db.silent(db.purge_cached_document("users", &user_id)).await?;
            Ok(stored)
        }
    }));
    let stored = unchecked.skip(switching).await?;
    // Signed out by another request since the device was read.
    if stored.is_empty() {
        return Err(missing());
    }
    let session = Session::from(&stored);
    reported(db.purge_cached_document("users", &session.user_id)).await?;

    let encoded = proofs::session_store(&session.user_id, &secret)?;
    let country = context.country_name(session.country_code.as_deref().unwrap_or(""));
    let owner = User::from(&owner);
    let payload = SessionModel {
        session: &session,
        user_name: owner.name.as_deref().unwrap_or(""),
        country_name: &country,
        current: true,
        secret: Some(&encoded),
        render: context.render(),
        attributes: context.session_attributes(),
    };
    context.event_param("userId", session.user_id.clone());
    context.event_param("sessionId", session.id.clone());
    context.event_payload_sensitive(&payload, SESSION_SENSITIVE);
    let mut response = context.ok(&payload);
    let key = context.cookie_names().session;
    context.fallback_cookie(&mut response, &key, &encoded);
    context.set_cookies(&mut response, &key, &encoded, session.expire.unwrap_or_else(Timestamp::now).unix());
    Ok(response)
}
