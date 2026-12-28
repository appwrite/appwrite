use appwrite_core::platform::params::CurrentUid;
use appwrite_core::platform::{Labels, Limit, Part, Route};
use appwrite_core::{param, params};

use crate::SESSIONS_WRITE;

params! { spec Params {
    param!("deviceId", CurrentUid, "Device ID. Use the string 'current' to reference the device of the current browser."),
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Ip], 100, 3600)];

pub const ROUTE: Route = route!(
    DELETE "/v1/account/devices/:deviceId",
    name: "deleteDevice",
    sdk: "deleteDevice",
    scopes: SESSIONS_WRITE,
    labels: Labels { abuse: LIMITS, admin_mode: true, ..Labels::NONE },
    summary: "Delete device",
    description: "Delete the account switching device for the current browser. Every session the device holds is signed out, each firing its own session delete event, the device is removed, and both the device and session cookies are cleared. Use the string 'current' to reference the current browser's device.",
    group: "devices",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(204, "none")],
    serve: Php
);
