//! `PUT /v1/users/:userId/mfa/recovery-codes`: `Modules/Users/Http/Users/MFA/RecoveryCodes/Update.php`.

use utopia_http::Response;

use appwrite_core::auth::backup_codes;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::MfaRecoveryCodesModel;
use appwrite_core::{Error, ErrorType, Result};
use appwrite_core::{ok, params};

use crate::base;
use crate::http::users::mfa::recovery_codes::store_codes;
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
} }

pub const ROUTE: Route = route!(
    PUT "/v1/users/:userId/mfa/recovery-codes",
    name: "updateUserMFARecoveryCodes",
    sdk: "updateMFARecoveryCodes",
    scopes: WRITE,
    summary: "Update MFA recovery codes (regenerate)",
    description: "/docs/references/users/update-mfa-recovery-codes.md",
    group: "mfa",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("mfaRecoveryCodes")],
    public: false,
    sdk_aliases: &[("updateMfaRecoveryCodes", "1.8.0")],
    event: "users.[userId].update.mfa.recovery-codes",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    serve: Rust(action)
);

/// `PUT /v1/users/:userId/mfa/recovery-codes` (regenerates).
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_for_change(&db, &params.user_id, &[]).await?;
    if user.mfa_recovery_codes.is_empty() {
        return Err(Error::new(ErrorType::UserRecoveryCodesNotFound));
    }
    let codes = backup_codes()?;
    store_codes(context, &db, &user, &codes).await?;
    let model = MfaRecoveryCodesModel { recovery_codes: &codes };
    context.event_payload_sensitive(&model, &["recoveryCodes"]);
    Ok(context.ok(&model))
}
