//! `PUT /v1/account/recovery/otp`: `Modules/Account/Http/Account/Recovery/OTP/Update.php`.

use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::auth::proofs;
use appwrite_core::platform::{Context, Labels, Limit, Part, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::base::{token_verify_of, verify_filed_token};
use crate::http::account::recovery::update::new_password;
use crate::http::account::recovery::{reset, reset_response};
use crate::{SESSIONS_WRITE, audit};

const LIMITS: &[Limit] =
    &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("tokenId|userId")], 10, 3600).everyone()];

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
/// its token's ID, or (older clients) by the `userId` the code's creation returned.
pub async fn action(context: &mut Context) -> Result<Response> {
    let token_id = context.optional_str("tokenId", "", &uid())?.unwrap_or_default();
    let secret = context.required_str("secret", &Text::new(256))?;
    let password = new_password(context)?;
    let user_id = context.optional_str("userId", "", &uid())?.unwrap_or_default();
    // One handle per request, so the guess limit counts it once whichever name carries it.
    if user_id.is_empty() == token_id.is_empty() {
        return Err(Error::with_message(ErrorType::GeneralArgumentInvalid, "Pass exactly one of tokenId and userId."));
    }
    let kind = Some(proofs::TOKEN_TYPE_RECOVERY_OTP);
    let (profile, verified) = if !token_id.is_empty() {
        verify_filed_token(context, &token_id, &secret, kind).await?
    } else {
        let db = context.db()?;
        let profile = db.get_document("users", &user_id, Vec::new(), false).await?;
        let verified = if profile.is_empty() { None } else { token_verify_of(&profile, kind, &secret) };
        match verified {
            Some(verified) => (profile, Some(verified)),
            // Clients that predate tokenId send the userId the creation returned: the token's ID.
            None => verify_filed_token(context, &user_id, &secret, kind).await?,
        }
    };
    let Some(verified) = verified else {
        return Err(Error::new(ErrorType::UserInvalidToken));
    };
    let id = profile.id().to_owned();
    let token = reset(context, profile, verified, &password).await?;
    Ok(reset_response(context, &id, &token))
}
