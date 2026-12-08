//! `PATCH /v1/users/:userId/mfa/recovery-codes`: `Modules/Users/Http/Users/MFA/RecoveryCodes/Create.php`.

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
    PATCH "/v1/users/:userId/mfa/recovery-codes",
    name: "createUserMFARecoveryCodes",
    sdk: "createMFARecoveryCodes",
    scopes: WRITE,
    event: "users.[userId].create.mfa.recovery-codes",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    action: action
);

/// `PATCH /v1/users/:userId/mfa/recovery-codes` (creates; responds 201).
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let user = base::user_for_change(context, &user_id, &[]).await?;
    if !user.mfa_recovery_codes.is_empty() {
        return Err(Error::new(ErrorType::UserRecoveryCodesAlreadyExists));
    }
    let codes = backup_codes()?;
    store_codes(context, &user, &codes).await?;
    let model = MfaRecoveryCodesModel { recovery_codes: &codes };
    context.event_payload_sensitive(&model, &["recoveryCodes"]);
    Ok(context.created(&model))
}
