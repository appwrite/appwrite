//! What a sign-in and a session extension do to the account switching device
//! the browser holds (`Appwrite\Auth\AuthDevice`): `attach`, `extend` and
//! `refreshCookie`.

use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Value};
use utopia_http::Response;

use crate::Result;
use crate::auth::proofs;
use crate::database::documents::{Attributes, Device};
use crate::platform::Context;

/// `AuthDevice::attach()`: the session joins `device` and becomes its active one. A session of
/// the same account the device held is replaced (deleted, its push targets queued for deletion
/// and the account's realtime connections dropped), and the device gets a new secret, so a copy
/// of its credential taken before the sign-in stops working. Returns the device as stored now,
/// carrying the cookie to issue.
pub async fn attach(context: &mut Context, device: &Device, session: &Document) -> Result<Device> {
    let db = context.db()?;
    let unchecked = db.authorization();
    let user_id = session.string_or_empty("userId");
    let user_internal_id = session.get("userInternalId").cloned().unwrap_or(Value::Null);
    let mut replaced = false;
    for held in &device.sessions {
        if held.id == session.id() || held.document.get("userInternalId") != Some(&user_internal_id) {
            continue;
        }
        unchecked.skip(db.delete_document("sessions", &held.id)).await?;
        replaced = true;
        let document = serde_json::json!({
            "$id": held.id,
            "$sequence": held.document.sequence_i64().to_string(),
            "$collection": "sessions",
            "userId": held.user_id,
            "userInternalId": held.document.string("userInternalId"),
        });
        let message = crate::event::delete_message(&context.project.message_payload(), "session_targets", document);
        context.enqueue(&context.state.config.queue_deletes, &message).await;
    }
    if replaced && !user_id.is_empty() {
        context.mqtt_revoke(&user_id).await;
    }

    let secret = proofs::session_secret();
    let mut updates = Document::default();
    updates.put("secret", Value::from(proofs::token_hash(&secret)?.as_str()));
    updates.put("activeSessionId", Value::from(session.id()));
    updates.put("activeSessionInternalId", Value::from(session.sequence_i64().to_string().as_str()));
    updates.put("expire", latest_expire(&device.document, session));
    unchecked.skip(db.update_document("devices", &device.id, updates)).await?;
    if !user_id.is_empty() {
        db.purge_cached_document("users", &user_id).await?;
    }
    db.purge_cached_document("devices", &device.id).await?;

    let stored = unchecked.skip(db.get_document("devices", &device.id, Vec::new(), false)).await?;
    let mut attached = Device::from(&stored);
    attached.cookie = proofs::session_store(&device.id, &secret)?;
    Ok(attached)
}

/// `AuthDevice::extend()`: the device holding `session` lives as long as its newest session.
/// `None` when the session is on no device or the device is gone. The device carries the
/// request's device cookie when it is the request's own device, to issue again.
pub async fn extend(
    context: &mut Context,
    session: &Document,
    request_device: Option<&Device>,
) -> Result<Option<Device>> {
    let device_id = session.string_or_empty("deviceId");
    if php_std::value::empty(&serde_json::Value::String(device_id.clone())) {
        return Ok(None);
    }
    let db = context.db()?;
    let unchecked = db.authorization();
    let stored = unchecked.skip(db.get_document("devices", &device_id, Vec::new(), false)).await?;
    if stored.is_empty() {
        return Ok(None);
    }
    let expire = latest_expire(&stored, session);
    let mut stored = stored;
    if Timestamp::of(Some(&expire)) != stored.datetime("expire") {
        let mut updates = Document::default();
        updates.put("expire", expire.clone());
        unchecked.skip(db.update_document("devices", &device_id, updates)).await?;
        db.purge_cached_document("devices", &device_id).await?;
        stored.put("expire", expire);
    }
    let mut device = Device::from(&stored);
    if let Some(own) = request_device.filter(|own| own.id == device_id) {
        device.cookie = own.cookie.clone();
    }
    Ok(Some(device))
}

/// `AuthDevice::latestExpire()`: the later of the device's and the session's expiry.
fn latest_expire(device: &Document, session: &Document) -> Value {
    let expire = device.get("expire").cloned().unwrap_or(Value::Null);
    let session_expire = session.datetime("expire");
    match (session_expire, device.datetime("expire")) {
        (Some(later), None) => later.into(),
        (Some(later), Some(current)) if later > current => later.into(),
        _ => expire,
    }
}

/// `AuthDevice::refreshCookie()`: issues the device cookie with the device's expiry, when the
/// device carries one to issue.
pub fn refresh_cookie(context: &Context, response: &mut Response, device: &Device) {
    let Some(expire) = device.expire.filter(|_| !device.cookie.is_empty()) else { return };
    let key = context.state.hooks.project_names(&context.project).device;
    context.refresh_device_cookie(response, &key, &device.cookie, expire.unix());
}
