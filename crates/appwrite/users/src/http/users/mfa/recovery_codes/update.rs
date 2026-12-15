//! `PUT /v1/users/:userId/mfa/recovery-codes`: `Modules/Users/Http/Users/MFA/RecoveryCodes/Update.php`.

use utopia_http::Response;

use appwrite_core::auth::backup_codes;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::MfaRecoveryCodesModel;
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::base;
use crate::http::users::mfa::recovery_codes::store_codes;
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    PUT "/v1/users/:userId/mfa/recovery-codes",
    name: "updateUserMFARecoveryCodes",
    sdk: "updateMFARecoveryCodes",
    scopes: WRITE,
    event: "users.[userId].update.mfa.recovery-codes",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    action: action
);

/// `PUT /v1/users/:userId/mfa/recovery-codes` (regenerates).
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let user = base::user_for_change(context, &user_id, &[]).await?;
    if user.mfa_recovery_codes.is_empty() {
        return Err(Error::new(ErrorType::UserRecoveryCodesNotFound));
    }
    let codes = backup_codes()?;
    store_codes(context, &user, &codes).await?;
    let model = MfaRecoveryCodesModel { recovery_codes: &codes };
    context.event_payload_sensitive(&model, &["recoveryCodes"]);
    Ok(context.ok(&model))
}
