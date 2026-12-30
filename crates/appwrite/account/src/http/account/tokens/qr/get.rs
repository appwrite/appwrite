//! The signed-in scanner reads the device requesting approval.

use utopia_http::Response;

use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Authentication, Labels, Limit, Part, Route};
use appwrite_core::{Error, ErrorType, Result, params};

use crate::{ACCOUNT, GROUPS_AUTH};

params! { Params {
    token_id: param!("tokenId", ProjectUid, "QR token ID, the `tokenId` query parameter of the scanned URL."),
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 60, 3600)];

pub const ROUTE: Route = route!(
    GET "/v1/account/tokens/qr/:tokenId",
    name: "getQRToken",
    sdk: "getQRToken",
    scopes: ACCOUNT,
    groups: GROUPS_AUTH,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::Qr), ..Labels::NONE },
    summary: "Get QR token",
    description: "Get a QR token by its unique ID, as the signed-in user who scanned its QR code. The response describes the device asking to be signed in, its IP, country, browser and operating system, and the security phrase if one was requested. Show these to the user before they approve or reject the sign-in with [Update QR token status](/docs/references/cloud/client-web/account#updateQRTokenStatus). The secret is never included.",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "qrToken")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let token = super::challenge(&context.db()?, &params.token_id, false).await?;
    if token.is_empty() {
        return Err(Error::new(ErrorType::UserInvalidToken));
    }
    Ok(context.ok(&super::output(context, &token, "")))
}
