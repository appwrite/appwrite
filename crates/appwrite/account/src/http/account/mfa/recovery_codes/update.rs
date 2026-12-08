//! `PATCH /v1/account/mfa/recovery-codes`: `Modules/Account/Http/Account/MFA/RecoveryCodes/Update.php`.

use utopia_http::Response;

use appwrite_core::auth::backup_codes;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::MfaRecoveryCodesModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::mfa::recovery_codes::store_codes;
use crate::{ACCOUNT, GROUPS_MFA_PROTECTED, audit};

pub const ROUTE: Route = route!(
    PATCH "/v1/account/mfa/recovery-codes",
    name: "updateMFARecoveryCodes",
    sdk: "updateMfaRecoveryCodes",
    scopes: ACCOUNT,
    event: "users.[userId].update.mfa",
    audit: audit("user.update", "user/{response.$id}"),
    groups: GROUPS_MFA_PROTECTED,
    dry_run: true,
    action: action
);

/// `PATCH /v1/account/mfa/recovery-codes`: regenerates the codes. The route
/// needs a recent MFA challenge (`mfaProtected`).
pub async fn action(context: &mut Context) -> Result<Response> {
    if context.user.as_ref().is_none_or(|user| user.mfa_recovery_codes.is_empty()) {
        return Err(Error::new(ErrorType::UserRecoveryCodesNotFound));
    }
    let codes = backup_codes()?;
    store_codes(context, &codes).await?;
    Ok(context.ok(&MfaRecoveryCodesModel { recovery_codes: &codes }))
}
