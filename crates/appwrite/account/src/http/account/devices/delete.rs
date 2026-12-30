//! `DELETE /v1/account/devices/:deviceId`: `Modules/Account/Http/Account/Devices/Delete.php`.

use utopia_database::datetime::Timestamp;
use utopia_http::Response;

use appwrite_core::database::documents::User;
use appwrite_core::database::reported;
use appwrite_core::platform::params::CurrentUid;
use appwrite_core::platform::{ActionContext, Emission, Labels, Limit, Part, Route};
use appwrite_core::response::{SESSION_SENSITIVE, SessionModel};
use appwrite_core::{Error, ErrorType, Result, params};

use super::{countries, user_names};
use crate::http::account::sessions::targets_message;
use crate::{SESSIONS_WRITE, audit};

params! { Params {
    device_id: param!("deviceId", CurrentUid, "Device ID. Use the string 'current' to reference the device of the current browser."),
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Ip], 100, 3600)];

pub const ROUTE: Route = route!(
    DELETE "/v1/account/devices/:deviceId",
    name: "deleteDevice",
    sdk: "deleteDevice",
    scopes: SESSIONS_WRITE,
    audit: audit("device.delete", "user/{user.$id}"),
    labels: Labels { abuse: LIMITS, admin_mode: true, ..Labels::NONE },
    dry_run: true,
    summary: "Delete device",
    description: "Delete the account switching device for the current browser. Every session the device holds is signed out, each firing its own session delete event, the device is removed, and both the device and session cookies are cleared. Use the string 'current' to reference the current browser's device.",
    group: "devices",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(204, "none")],
    serve: Rust(action)
);

/// Signs every session of the browser's device out, each with its own event, and deletes the
/// device.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let device = context
        .auth_device()
        .await?
        .filter(|device| device.matches_id(params.device_id.as_deref()))
        .ok_or_else(|| Error::new(ErrorType::UserDeviceNotFound))?;
    let names = user_names(context, &device).await?;
    let countries = countries(context, &device);
    let active = device.active_session_id.as_deref().unwrap_or("");

    let db = context.db()?;
    let unchecked = db.authorization();
    let mut users: Vec<&str> = Vec::new();
    context.commit();
    for (session, country) in device.sessions.iter().zip(&countries) {
        unchecked.skip(User::end_sessions(&db, &session.user_id, &[&session.id])).await?;
        if !session.user_id.is_empty() && !users.contains(&session.user_id.as_str()) {
            users.push(&session.user_id);
        }
        let payload = SessionModel {
            session,
            user_name: names.get(&session.user_id).map(String::as_str).unwrap_or(""),
            country_name: country,
            current: session.id == active,
            secret: None,
            render: context.render(),
            attributes: context.session_attributes(),
        };
        let emission = Emission {
            event: "users.[userId].sessions.[sessionId].delete".to_owned(),
            params: vec![("userId".to_owned(), session.user_id.clone()), ("sessionId".to_owned(), session.id.clone())],
            payload: appwrite_core::response::current(&payload).into(),
            sensitive: SESSION_SENSITIVE.iter().map(|key| (*key).to_owned()).collect(),
            database: None,
            bucket: None,
        };
        let message = targets_message(context, session);
        context.events().deletes.push(message);
        context.events().batch.push(emission);
    }
    unchecked.skip(db.delete_document("devices", &device.id)).await?;
    for user in users {
        reported(db.purge_cached_document("users", user)).await?;
        context.mqtt_revoke(user).await;
    }

    let mut response = context.no_content();
    context.clear_fallback_cookies(&mut response);
    let names = context.cookie_names();
    let expired = Timestamp::now().unix() - 3600;
    context.set_cookies(&mut response, &names.device, "", expired);
    context.set_cookies(&mut response, &names.session, "", expired);
    Ok(response)
}
