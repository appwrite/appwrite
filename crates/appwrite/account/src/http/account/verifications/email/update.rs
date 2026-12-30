//! `PUT /v1/account/verifications/email`: `Modules/Account/Http/Account/Verifications/Email/Update.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::auth::proofs;
use appwrite_core::params;
use appwrite_core::platform::params::{RequiredText, SdkOptions, Uid};
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Route};

use crate::http::account::verifications::{redeem, respond};
use crate::{PUBLIC, audit};

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("userId")], 10, 3600).everyone()];

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    secret: param!("secret", RequiredText(256), "Valid verification token."),
} }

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
    summary: "Update email verification (confirmation)",
    description: "/docs/references/account/update-email-verification.md",
    group: "verification",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "token")],
    sdk_options: SdkOptions::CurrentFirst,
    sdk_current: "updateEmailVerification",
    sdk_aliases: &[("updateVerification", "1.8.0")],
    serve: Rust(action)
);

/// `PUT /v1/account/verifications/email`: the emailed link's secret proves the account's
/// address. The token is spent.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let user_id = params.user_id;
    let secret = params.secret;
    let token = redeem(context, &user_id, proofs::TOKEN_TYPE_VERIFICATION, &secret, "emailVerification").await?;
    Ok(respond(context, &token, None, "", false))
}
