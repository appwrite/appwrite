//! `GET /v1/account/devices/:deviceId`: `Modules/Account/Http/Account/Devices/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::params::CurrentUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result};
use appwrite_core::{ok, params};

use super::{countries, model, user_names};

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

    let names = user_names(context, &device).await?;
    let countries = countries(context, &device);
    Ok(context.ok(&model(context, &device, &names, &countries)))
}
