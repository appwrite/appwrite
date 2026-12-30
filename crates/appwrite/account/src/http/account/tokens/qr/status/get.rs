//! The device that requested sign-in polls for the scanner's decision.

use serde_json::json;
use utopia_database::Document;
use utopia_http::Response;

use appwrite_core::auth::token_verify;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::params::{ProjectUid, RequiredText};
use appwrite_core::platform::{ActionContext, Authentication, Labels, Limit, Part, Route};
use appwrite_core::{Error, ErrorType, Result, params};

use crate::{GROUPS_AUTH, SESSIONS_WRITE};

params! { Params {
    token_id: param!("tokenId", ProjectUid, "QR token ID."),
    secret: param!("secret", RequiredText(512), "QR token secret, returned when the token was created."),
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
    groups: GROUPS_AUTH,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::Qr), ..Labels::NONE },
    summary: "Get QR token status",
    description: "Get the status of a QR token from the device that created it, using the token ID and the secret returned by [Create QR token](/docs/references/cloud/client-web/account#createQRToken). Poll this endpoint every few seconds while the QR code is shown, or subscribe to the `qrTokens.{tokenId}` [Realtime](/docs/apis/realtime) channel and call it once after each time you connect, to catch a decision made before you were listening. The status is `pending` until the signed-in user decides, then `approved` or `rejected`, and `expired` if nobody decided in time. Once it is `approved`, the response includes the ID of the user who approved, and the token ID and secret can be exchanged for a session with [Create session](/docs/references/cloud/client-web/account#createSession).",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "qrTokenApproval")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let token = super::super::challenge(&context.db()?, &params.token_id, false).await?;
    // PHP also verifies the proof for an empty challenge before returning the same refusal.
    if !token_verify(&params.secret, token.string("token").as_deref().unwrap_or_default()) || token.is_empty() {
        return Err(Error::new(ErrorType::UserInvalidToken));
    }

    Ok(context.ok(&approval(&token)))
}

fn approval(token: &Document) -> serde_json::Value {
    let qr = token.json("qr").unwrap_or_default();
    let status = super::super::status(&qr, token.datetime("expire"));
    let user_id = if status == "approved" { token.string("userId").unwrap_or_default() } else { String::new() };
    json!({ "tokenId": token.id(), "status": status, "userId": user_id })
}
