//! `GET /v1/account/devices/:deviceId`: `Modules/Account/Http/Account/Devices/Get.php`.

use std::collections::HashMap;

use utopia_database::Query;
use utopia_http::Response;

use appwrite_core::database::documents::{self, User};
use appwrite_core::database::filters;
use appwrite_core::platform::params::CurrentUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::{DeviceModel, Render, SessionModel};
use appwrite_core::{Error, ErrorType, Result};
use appwrite_core::{ok, params};

// Guests read their device too: `sessions.write` is the one scope of this service
// their role holds.

params! { Params {
    device_id: param!("deviceId", CurrentUid, "Device ID. Use the string 'current' to reference the device of the current browser."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/account/devices/:deviceId",
    name: "getDevice",
    sdk: "getDevice",
    scopes: &["sessions.write"],
    summary: "Get device",
    description: "Get the account switching device for the current browser, including every session it holds, the name of the user each session belongs to, and the ID of the active session. Use the string 'current' to reference the current browser's device.",
    group: "devices",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[ok!("device")],
    serve: Rust(action)
);

/// `GET /v1/account/devices/:deviceId`: the device the request carries, and
/// no other (`current` names it too).
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let device = context
        .auth_device()
        .await?
        .filter(|device| device.matches_id(params.device_id.as_deref()))
        .ok_or_else(|| Error::new(ErrorType::UserDeviceNotFound))?;

    // `AuthDevice::present()`: each session with the name of its user, the
    // active one marked current, and without the provider's credentials (a
    // device holds other users' sessions). No response filter rewrites the
    // sessions of a device, so they render in the latest format.
    let names = user_names(context, device.sessions.iter().map(|session| session.user_id.as_str())).await?;
    let countries: Vec<String> =
        device.sessions.iter().map(|s| context.country_name(s.country_code.as_deref().unwrap_or(""))).collect();
    let render = context.render();
    let attributes = context.session_attributes();
    let active = device.active_session_id.as_deref().unwrap_or("");
    let sessions = device
        .sessions
        .iter()
        .zip(&countries)
        .map(|(session, country)| SessionModel {
            session,
            user_name: names.get(session.user_id.as_str()).map(String::as_str).unwrap_or(""),
            country_name: country,
            current: session.id == active,
            secret: None,
            render: Render { sensitive: render.sensitive, hide_credentials: true, format: None },
            attributes,
        })
        .collect();
    Ok(context.ok(&DeviceModel { device: &device, sessions, render }))
}

/// `AuthDevice::userNames()`: the name of each user in `ids`, by id, read
/// with authorization skipped. Only the name is read: none of the users'
/// sub-queries run.
async fn user_names<'a>(
    context: &mut ActionContext<'_>,
    ids: impl Iterator<Item = &'a str>,
) -> Result<HashMap<String, String>> {
    let mut distinct: Vec<&str> = Vec::new();
    for id in ids {
        if !id.is_empty() && !distinct.contains(&id) {
            distinct.push(id);
        }
    }
    if distinct.is_empty() {
        return Ok(HashMap::new());
    }
    let db = context.db()?;
    let queries = vec![Query::limit(distinct.len() as i64), Query::equal("$id", distinct)];
    let skipped = filters::names(filters::USERS_SUBQUERIES);
    let users = db
        .authorization()
        .skip(db.skip_filters(Some(skipped.as_slice()), documents::find::<User>(&db, "users", queries)))
        .await?;
    Ok(users.into_iter().map(|user| (user.id, user.name.unwrap_or_default())).collect())
}
