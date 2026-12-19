use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Labels, Limit, Part, Route};
use appwrite_core::{param, params};

use crate::ACCOUNT;

params! { spec Params {
    param!("tokenId", ProjectUid, "QR token ID, the `tokenId` query parameter of the scanned URL."),
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 60, 3600)];

pub const ROUTE: Route = route!(
    GET "/v1/account/tokens/qr/:tokenId",
    name: "getQRToken",
    sdk: "getQRToken",
    scopes: ACCOUNT,
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    summary: "Get QR token",
    description: "Get a QR token by its unique ID, as the signed-in user who scanned its QR code. The response describes the device asking to be signed in, its IP, country, browser and operating system, and the security phrase if one was requested. Show these to the user before they approve or reject the sign-in with [Update QR token status](/docs/references/cloud/client-web/account#updateQRTokenStatus). The secret is never included.",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "qrToken")],
    serve: Php
);
