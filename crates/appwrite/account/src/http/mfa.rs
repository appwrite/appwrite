//! The account's multi-factor authentication, as it stands.

use utopia_http::Response;

use appwrite_core::database::documents::User;
use appwrite_core::platform::Context;
use appwrite_core::response::{MfaFactorsModel, MfaRecoveryCodesModel};
use appwrite_core::{Error, ErrorType, Result};

/// `GET /v1/account/mfa/factors`.
pub async fn factors(context: &mut Context) -> Result<Response> {
    let model = match context.roles_user() {
        Some(user) => MfaFactorsModel::of(&context.project, user),
        None => MfaFactorsModel::of(&context.project, &User::default()),
    };
    Ok(context.ok(&model))
}

/// `GET /v1/account/mfa/recovery-codes`: the caller's own. The route refuses
/// an impersonator (`impersonation: deny`) and needs a recent MFA challenge
/// (`mfaProtected`).
pub async fn recovery_codes(context: &mut Context) -> Result<Response> {
    let codes = context.user.as_ref().map(|user| user.mfa_recovery_codes.as_slice()).unwrap_or_default();
    if codes.is_empty() {
        return Err(Error::new(ErrorType::UserRecoveryCodesNotFound));
    }
    Ok(context.ok(&MfaRecoveryCodesModel { recovery_codes: codes }))
}
