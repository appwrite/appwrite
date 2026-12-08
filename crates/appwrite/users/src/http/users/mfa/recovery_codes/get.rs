//! `GET /v1/users/:userId/mfa/recovery-codes`: `Modules/Users/Http/Users/MFA/RecoveryCodes/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::{Context, Route};
use appwrite_core::response::MfaRecoveryCodesModel;
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::WRITE;
use crate::base;

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/mfa/recovery-codes",
    name: "getUserMFARecoveryCodes",
    sdk: "getMFARecoveryCodes",
    scopes: WRITE,
    action: action
);

/// `GET /v1/users/:userId/mfa/recovery-codes`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let user = base::user_or_404(context, &user_id).await?;
    if user.mfa_recovery_codes.is_empty() {
        return Err(Error::new(ErrorType::UserRecoveryCodesNotFound));
    }
    Ok(context.ok(&MfaRecoveryCodesModel { recovery_codes: &user.mfa_recovery_codes }))
}
