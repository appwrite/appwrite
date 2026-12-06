//! `PUT /v1/account/verifications/email`: `Modules/Account/Http/Account/Verifications/Email/Update.php`.

use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::auth::proofs;
use appwrite_core::platform::{Context, Labels, Limit, Part, Route};
use appwrite_core::validators::uid;

use crate::http::account::verifications::{redeem, respond};
use crate::{PUBLIC, audit};

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("userId")], 10, 3600).everyone()];

pub const ROUTE: Route = route!(
    PUT "/v1/account/verifications/email",
    aliases: &["/v1/account/verification"],
    name: "updateEmailVerification",
    sdk: "updateEmailVerification",
    scopes: PUBLIC,
    event: "users.[userId].verification.[tokenId].update",
    audit: audit("verification.update", "user/{response.userId}"),
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    action: action
);

/// `PUT /v1/account/verifications/email`: the emailed link's secret proves the account's
/// address. The token is spent.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let secret = context.required_str("secret", &Text::new(256))?;
    let token = redeem(context, &user_id, proofs::TOKEN_TYPE_VERIFICATION, &secret, "emailVerification").await?;
    Ok(respond(context, &token, None, "", false))
}
