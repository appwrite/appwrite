use appwrite_core::platform::params::Bool;
use appwrite_core::platform::{Labels, Limit, Part, Route};
use appwrite_core::{param, params};

use crate::SESSIONS_WRITE;
use crate::http::fields::Field::Redirect;

params! { spec Params {
    param!("url", Redirect, "URL the QR code opens on the signed-in device. The token ID is added to it as the `tokenId` query parameter. Only URLs from hostnames in your project platform list are allowed. This requirement helps to prevent an [open redirect](https://cheatsheetseries.owasp.org/cheatsheets/Unvalidated_Redirects_and_Forwards_Cheat_Sheet.html) attack against your project API."),
    param!("phrase", Bool(false), "Toggle for security phrase. If enabled, a randomly generated phrase is included in the response and shown to the user who approves the sign-in. Confirming phrases match increases the security of your authentication flow."),
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Url, Part::Ip], 60, 3600)];

pub const ROUTE: Route = route!(
    POST "/v1/account/tokens/qr",
    name: "createQRToken",
    sdk: "createQRToken",
    scopes: SESSIONS_WRITE,
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    summary: "Create QR token",
    description: "Start signing in on this device by approving the sign-in from another device where the user is already signed in. Show the returned `url` as a QR code, for example with the [QR code avatar](/docs/references/cloud/client-web/avatars#getQR), and keep the returned `secret` on this device. The signed-in device scans the code, reads the request with [Get QR token](/docs/references/cloud/client-web/account#getQRToken) and approves or rejects it with [Update QR token status](/docs/references/cloud/client-web/account#updateQRTokenStatus). Meanwhile, poll [Get QR token status](/docs/references/cloud/client-web/account#getQRTokenStatus) with the token ID and secret, or subscribe to the `qrTokens.{tokenId}` [Realtime](/docs/apis/realtime) channel. Once the status is `approved`, exchange the token ID and secret for a session with [Create session](/docs/references/cloud/client-web/account#createSession). The token expires after 5 minutes.",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "qrToken")],
    serve: Php
);
