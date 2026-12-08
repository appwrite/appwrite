//! `GET /v1/account/devices/:deviceId`: `Modules/Account/Http/Account/Devices/Get.php`.

use std::collections::HashMap;

use utopia_database::{PermissionType, Query};
use utopia_http::Response;

use appwrite_core::database::documents::Attributes;
use appwrite_core::database::filters;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::{DeviceModel, Render, SessionModel};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

// Guests read their device too: `sessions.write` is the one scope of this service
// their role holds.
pub const ROUTE: Route = route!(
    GET "/v1/account/devices/:deviceId",
    name: "getDevice",
    sdk: "getDevice",
    scopes: &["sessions.write"],
    action: action
);

/// `GET /v1/account/devices/:deviceId`: the device the request carries, and
/// no other (`current` names it too).
pub async fn action(context: &mut Context) -> Result<Response> {
    let device_id = context.optional_str("deviceId", "current", &uid())?;
    let Some(device) = context.auth_device().await? else {
        return Err(Error::new(ErrorType::UserDeviceNotFound));
    };
    if device_id.as_deref() != Some("current") && device_id.as_deref() != Some(device.id.as_str()) {
        return Err(Error::new(ErrorType::UserDeviceNotFound));
    }

    // `AuthDevice::present()`: each session with the name of its user, the
    // active one marked current, and without the provider's credentials (a
    // device holds other users' sessions). No response filter rewrites the
    // sessions of a device, so they render in the latest format.
    let names = user_names(context, device.sessions.iter().map(|session| session.user_id.as_str())).await?;
    let countries: Vec<String> =
        device.sessions.iter().map(|s| context.country_name(s.country_code.as_deref().unwrap_or(""))).collect();
    let render = context.render();
    let attributes = context.state.hooks.session_attributes(context);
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
async fn user_names<'a>(context: &mut Context, ids: impl Iterator<Item = &'a str>) -> Result<HashMap<String, String>> {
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
        .skip(db.skip_filters(Some(skipped.as_slice()), db.find("users", queries, PermissionType::Read)))
        .await?;
    Ok(users.iter().map(|user| (user.id().to_owned(), user.string_or_empty("name"))).collect())
}
