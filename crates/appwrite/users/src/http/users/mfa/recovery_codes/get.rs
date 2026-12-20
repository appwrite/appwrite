//! `GET /v1/users/:userId/mfa/recovery-codes`: `Modules/Users/Http/Users/MFA/RecoveryCodes/Get.php`.

use crate::WRITE;
use crate::base;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::MfaRecoveryCodesModel;
use appwrite_core::{Error, ErrorType, Result};
use appwrite_core::{ok, params};
use utopia_http::Response;

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/mfa/recovery-codes",
    name: "getUserMFARecoveryCodes",
    sdk: "getMFARecoveryCodes",
    scopes: WRITE,
    summary: "Get MFA recovery codes",
    description: "/docs/references/users/get-mfa-recovery-codes.md",
    group: "mfa",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("mfaRecoveryCodes")],
    sdk_aliases: &[("getMfaRecoveryCodes", "1.8.0")],
    serve: Rust(action)
);

/// `GET /v1/users/:userId/mfa/recovery-codes`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_user(&db, &params.user_id).await?;
    if user.mfa_recovery_codes.is_empty() {
        return Err(Error::new(ErrorType::UserRecoveryCodesNotFound));
    }
    Ok(context.ok(&MfaRecoveryCodesModel { recovery_codes: &user.mfa_recovery_codes }))
}
