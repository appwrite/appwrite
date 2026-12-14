//! `PUT /v1/account/verifications/phone`: `Modules/Account/Http/Account/Verifications/Phone/Update.php`.

use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::auth::proofs;
use appwrite_core::database::documents::Token;
use appwrite_core::platform::{Context, Labels, Limit, Part, Route};
use appwrite_core::response::TokenModel;
use appwrite_core::validators::uid;

use crate::http::account::verifications::redeem;
use crate::{PUBLIC, audit};

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("userId")], 10, 3600).everyone()];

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
    action: action
);

/// `PUT /v1/account/verifications/phone`: the SMS code proves the account's number. The code
/// is spent.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let secret = context.required_str("secret", &Text::new(256))?;
    let token = redeem(context, &user_id, proofs::TOKEN_TYPE_PHONE, &secret, "phoneVerification").await?;
    let token = Token::from(&token);
    context.event_param("userId", user_id);
    context.event_param("tokenId", token.id.clone());
    Ok(context.ok(&TokenModel { token: &token, secret: None, phrase: "", reveal: false, render: context.render() }))
}
