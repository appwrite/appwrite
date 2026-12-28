use appwrite_core::params;
use appwrite_core::platform::{Labels, Limit, Part, Route};

use crate::SESSIONS_WRITE;

params! { spec Params {
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Ip], 50, 3600)];

pub const ROUTE: Route = route!(
    POST "/v1/account/devices",
    name: "createDevice",
    sdk: "createDevice",
    scopes: SESSIONS_WRITE,
    labels: Labels { abuse: LIMITS, admin_mode: true, ..Labels::NONE },
    summary: "Create device",
    description: "Create an account switching device. A device is a container, scoped to one browser or app install, that holds multiple sessions and tracks which one is active. Once a device exists, session creation endpoints attach the new session to it automatically, so a single browser can stay signed in to several accounts and switch between them. A device holds at most one session per user: signing in again as a user it already holds replaces that user's session. The device lives as long as its newest session.\n\nThe device secret is returned in a cookie. Run this on app start: if the browser already has a valid device, the existing one is returned with the same status code instead of an error, so it is always safe to call.\n\nEvery session that joins the device rotates the device secret and re-issues the cookie, so an earlier copy of the secret stops working. A client that keeps the secret itself, rather than relying on the cookie, must replace it from each session response.",
    group: "devices",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "device")],
    serve: Php
);
