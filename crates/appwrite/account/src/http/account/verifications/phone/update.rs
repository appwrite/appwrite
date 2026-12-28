//! `PUT /v1/account/verifications/phone`: `Modules/Account/Http/Account/Verifications/Phone/Update.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::auth::proofs;
use appwrite_core::database::documents::Token;
use appwrite_core::params;
use appwrite_core::platform::params::{RequiredText, Uid};
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Route};
use appwrite_core::response::TokenModel;

use crate::http::account::verifications::redeem;
use crate::{PUBLIC, audit};

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("userId")], 10, 3600).everyone()];

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    secret: param!("secret", RequiredText(256), "Valid verification token."),
} }

pub const ROUTE: Route = route!(
    PUT "/v1/account/verifications/phone",
    aliases: &["/v1/account/verification/phone"],
    name: "updatePhoneVerification",
    sdk: "updatePhoneVerification",
    scopes: PUBLIC,
    event: "users.[userId].verification.[tokenId].update",
    audit: audit("verification.update", "user/{response.userId}"),
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    summary: "Update phone verification (confirmation)",
    description: "/docs/references/account/update-phone-verification.md",
    group: "verification",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "token")],
    serve: Rust(action)
);

/// `PUT /v1/account/verifications/phone`: the SMS code proves the account's number. The code
/// is spent.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let user_id = params.user_id;
    let secret = params.secret;
    let token = redeem(context, &user_id, proofs::TOKEN_TYPE_PHONE, &secret, "phoneVerification").await?;
    let token = Token::from(&token);
    context.event_param("userId", user_id);
    context.event_param("tokenId", token.id.clone());
    Ok(context.ok(&TokenModel { token: &token, secret: None, phrase: "", reveal: false, render: context.render() }))
}
