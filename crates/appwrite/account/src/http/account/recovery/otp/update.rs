//! `PUT /v1/account/recovery/otp`: `Modules/Account/Http/Account/Recovery/OTP/Update.php`.

use utopia_http::Response;

use appwrite_core::auth::proofs;
use appwrite_core::params;
use appwrite_core::platform::params::{RequiredText, Uid};
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::base::verify_token;
use crate::http::account::recovery::{reset, reset_response};
use crate::http::inputs::NewPassword;
use crate::{SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("tokenId")], 10, 3600).everyone()];

params! { Params {
    token_id: param!("tokenId", Uid, "Token ID: the `$id` of the token createRecoveryOTP returned."),
    secret: param!("secret", RequiredText(256), "Valid recovery OTP code."),
    password: param!("password", NewPassword, "New user password. Must be between 8 and 256 chars."),
} }

pub const ROUTE: Route = route!(
    PUT "/v1/account/recovery/otp",
    name: "updateRecoveryOTP",
    sdk: "updateRecoveryOTP",
    scopes: SESSIONS_WRITE,
    event: "users.[userId].recovery.[tokenId].update",
    audit: audit("recovery.update", "user/{response.userId}"),
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    summary: "Update password recovery (OTP)",
    description: "/docs/references/account/update-recovery-otp.md",
    group: "recovery",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "token")],
    serve: Rust(action)
);

/// `PUT /v1/account/recovery/otp`: the emailed code sets a new password. The code is named by
/// its token's ID (older clients' `userId`, which the 2.8.0 request filter renames).
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let token_id = params.token_id;
    let secret = params.secret;
    let password = params.password;
    let (profile, verified) = verify_token(context, &token_id, &secret, Some(proofs::TOKEN_TYPE_RECOVERY_OTP)).await?;
    let Some(verified) = verified else {
        return Err(Error::new(ErrorType::UserInvalidToken));
    };
    let id = profile.id().to_owned();
    let token = reset(context, profile, verified, &password).await?;
    Ok(reset_response(context, &id, &token))
}
