use appwrite_core::platform::params::{ProjectUid, RequiredText};
use appwrite_core::platform::{Labels, Limit, Part, Route};
use appwrite_core::{param, params};

use crate::SESSIONS_WRITE;

params! { spec Params {
    param!("tokenId", ProjectUid, "QR token ID."),
    param!("secret", RequiredText(512), "QR token secret, returned when the token was created."),
} }

const LIMITS: &[Limit] = &[
    Limit::attempts(&[Part::Url, Part::Ip, Part::Param("tokenId")], 300, 300).everyone(),
    Limit::failures(&[Part::ProjectId, Part::Url, Part::Ip], 100, 3600),
];

pub const ROUTE: Route = route!(
    GET "/v1/account/tokens/qr/:tokenId/status",
    name: "getQRTokenStatus",
    sdk: "getQRTokenStatus",
    scopes: SESSIONS_WRITE,
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    summary: "Get QR token status",
    description: "Get the status of a QR token from the device that created it, using the token ID and the secret returned by [Create QR token](/docs/references/cloud/client-web/account#createQRToken). Poll this endpoint every few seconds while the QR code is shown, or subscribe to the `qrTokens.{tokenId}` [Realtime](/docs/apis/realtime) channel and call it once after each time you connect, to catch a decision made before you were listening. The status is `pending` until the signed-in user decides, then `approved` or `rejected`, and `expired` if nobody decided in time. Once it is `approved`, the response includes the ID of the user who approved, and the token ID and secret can be exchanged for a session with [Create session](/docs/references/cloud/client-web/account#createSession).",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "qrTokenApproval")],
    serve: Php
);
