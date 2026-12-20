//! `GET /v1/account/mfa/recovery-codes`: `Modules/Account/Http/Account/MFA/RecoveryCodes/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::{ActionContext, Impersonation, Labels, Route};
use appwrite_core::response::MfaRecoveryCodesModel;
use appwrite_core::{Error, ErrorType, Result};
use appwrite_core::{ok, params};

use crate::{ACCOUNT, GROUPS_MFA_PROTECTED};

params! { Params {} }

pub const ROUTE: Route = route!(
    GET "/v1/account/mfa/recovery-codes",
    name: "getMFARecoveryCodes",
    sdk: "getMfaRecoveryCodes",
    scopes: ACCOUNT,
    groups: GROUPS_MFA_PROTECTED,
    labels: Labels { impersonation: Some(Impersonation::Deny), ..Labels::NONE },
    summary: "List MFA recovery codes",
    description: "/docs/references/account/get-mfa-recovery-codes.md",
    group: "mfa",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[ok!("mfaRecoveryCodes")],
    sdk_current: "getMFARecoveryCodes",
    sdk_aliases: &[("getMfaRecoveryCodes", "1.8.0")],
    serve: Rust(action)
);

/// `GET /v1/account/mfa/recovery-codes`: the caller's own. The route refuses
/// an impersonator (`impersonation: deny`) and needs a recent MFA challenge
/// (`mfaProtected`).
pub async fn action(context: &mut ActionContext<'_>, _params: Params) -> Result<Response> {
    let codes = context.user().map(|user| user.mfa_recovery_codes.as_slice()).unwrap_or_default();
    if codes.is_empty() {
        return Err(Error::new(ErrorType::UserRecoveryCodesNotFound));
    }
    Ok(context.ok(&MfaRecoveryCodesModel { recovery_codes: codes }))
}
