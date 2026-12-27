//! `PATCH /v1/users/:userId/mfa/recovery-codes`: `Modules/Users/Http/Users/MFA/RecoveryCodes/Create.php`.

use utopia_http::Response;

use appwrite_core::auth::backup_codes;
use appwrite_core::params;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::MfaRecoveryCodesModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::base;
use crate::http::users::mfa::recovery_codes::store_codes;
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/mfa/recovery-codes",
    name: "createUserMFARecoveryCodes",
    sdk: "createMFARecoveryCodes",
    scopes: WRITE,
    summary: "Create MFA recovery codes",
    description: "/docs/references/users/create-mfa-recovery-codes.md",
    group: "mfa",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "mfaRecoveryCodes")],
    sdk_aliases: &[("createMfaRecoveryCodes", "1.8.0")],
    event: "users.[userId].create.mfa.recovery-codes",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    serve: Rust(action)
);

/// `PATCH /v1/users/:userId/mfa/recovery-codes` (creates; responds 201).
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_for_change(&db, &params.user_id, &[]).await?;
    if !user.mfa_recovery_codes.is_empty() {
        return Err(Error::new(ErrorType::UserRecoveryCodesAlreadyExists));
    }
    let codes = backup_codes()?;
    store_codes(context, &db, &user, &codes).await?;
    let model = MfaRecoveryCodesModel { recovery_codes: &codes };
    context.event_payload_sensitive(&model, &["recoveryCodes"]);
    Ok(context.created(&model))
}
