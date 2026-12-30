//! `POST /v1/account/mfa/recovery-codes`: `Modules/Account/Http/Account/MFA/RecoveryCodes/Create.php`.

use utopia_http::Response;

use appwrite_core::auth::backup_codes;
use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::MfaRecoveryCodesModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::mfa::recovery_codes::store_codes;
use crate::{ACCOUNT, audit};

params! { Params {} }

pub const ROUTE: Route = route!(
    POST "/v1/account/mfa/recovery-codes",
    name: "createMFARecoveryCodes",
    sdk: "createMfaRecoveryCodes",
    scopes: ACCOUNT,
    event: "users.[userId].update.mfa",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    summary: "Create MFA recovery codes",
    description: "/docs/references/account/create-mfa-recovery-codes.md",
    group: "mfa",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "mfaRecoveryCodes")],
    sdk_current: "createMFARecoveryCodes",
    sdk_aliases: &[("createMfaRecoveryCodes", "1.8.0")],
    serve: Rust(action)
);

/// `POST /v1/account/mfa/recovery-codes`. Once MFA is in force, issuing the
/// codes needs a recent challenge, which a request without a session (an
/// account key) cannot have completed.
pub async fn action(context: &mut ActionContext<'_>, _params: Params) -> Result<Response> {
    let enforced = context.user().is_some_and(|user| user.minimum_factors() > 1);
    if enforced && !context.session().is_some_and(|session| session.challenge_recent()) {
        return Err(Error::new(ErrorType::UserChallengeRequired));
    }
    if context.user().is_some_and(|user| !user.mfa_recovery_codes.is_empty()) {
        return Err(Error::new(ErrorType::UserRecoveryCodesAlreadyExists));
    }
    let codes = backup_codes()?;
    store_codes(context, &codes).await?;
    Ok(context.created(&MfaRecoveryCodesModel { recovery_codes: &codes }))
}
