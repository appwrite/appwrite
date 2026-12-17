//! `PUT /v1/account/recovery/otp`: `Modules/Account/Http/Account/Recovery/OTP/Update.php`.

use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::auth::proofs;
use appwrite_core::platform::ActionContext;
use appwrite_core::platform::{Context, Labels, Limit, Part, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::base::verify_token;
use crate::http::account::recovery::update::new_password;
use crate::http::account::recovery::{reset, reset_response};
use crate::{SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("tokenId")], 10, 3600).everyone()];

pub const ROUTE: Route = route!(
    PUT "/v1/account/recovery/otp",
    name: "updateRecoveryOTP",
    sdk: "updateRecoveryOTP",
    scopes: SESSIONS_WRITE,
    event: "users.[userId].recovery.[tokenId].update",
    audit: audit("recovery.update", "user/{response.userId}"),
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    action: action
);

/// `PUT /v1/account/recovery/otp`: the emailed code sets a new password. The code is named by
/// its token's ID (older clients' `userId`, which the 2.8.0 request filter renames).
pub async fn action(context: &mut Context) -> Result<Response> {
    let token_id = context.required_str("tokenId", &uid())?;
    let secret = context.required_str("secret", &Text::new(256))?;
    let password = new_password(context)?;
    let (profile, verified) =
        verify_token(&mut ActionContext::new(context), &token_id, &secret, Some(proofs::TOKEN_TYPE_RECOVERY_OTP))
            .await?;
    let Some(verified) = verified else {
        return Err(Error::new(ErrorType::UserInvalidToken));
    };
    let id = profile.id().to_owned();
    let token = reset(context, profile, verified, &password).await?;
    Ok(reset_response(context, &id, &token))
}
