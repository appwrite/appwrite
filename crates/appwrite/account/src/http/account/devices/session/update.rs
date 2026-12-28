use appwrite_core::platform::params::{CurrentUid, ProjectUid};
use appwrite_core::platform::{Labels, Limit, Part, Route};
use appwrite_core::{param, params};

use crate::SESSIONS_WRITE;

params! { spec Params {
    param!("deviceId", CurrentUid, "Device ID. Use the string 'current' to reference the device of the current browser."),
    param!("sessionId", ProjectUid, "ID of the session, held by the device, to make active."),
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Ip], 100, 3600)];

pub const ROUTE: Route = route!(
    PATCH "/v1/account/devices/:deviceId/session",
    name: "updateDeviceSession",
    sdk: "updateDeviceSession",
    scopes: SESSIONS_WRITE,
    labels: Labels { abuse: LIMITS, admin_mode: true, ..Labels::NONE },
    summary: "Update device session",
    description: "Switch the active account on an account switching device to one of the sessions it holds. The chosen session becomes active and its secret is written to the browser's session cookie, so subsequent requests authenticate as that account. Use the string 'current' to reference the current browser's device.\n\nSwitching rotates the chosen session's secret. Any other holder of that session, such as a copy kept elsewhere, stops working, so a session should not be shared across devices.",
    group: "devices",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "session")],
    serve: Php
);
