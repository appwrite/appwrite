//! `DELETE /v1/account/mfa/authenticators/:type`: `Modules/Account/Http/Account/MFA/Authenticators/Delete.php`.

use utopia_http::Response;
use utopia_validators::object::WhiteList;

use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::mfa::TOTP;
use crate::{ACCOUNT, GROUPS_MFA_PROTECTED, audit};

pub const ROUTE: Route = route!(
    DELETE "/v1/account/mfa/authenticators/:type",
    name: "deleteMFAAuthenticator",
    sdk: "deleteMfaAuthenticator",
    scopes: ACCOUNT,
    event: "users.[userId].delete.mfa",
    audit: audit("user.update", "user/{user.$id}"),
    groups: GROUPS_MFA_PROTECTED,
    dry_run: true,
    action: action
);

/// `DELETE /v1/account/mfa/authenticators/:type`. The route needs a recent
/// MFA challenge (`mfaProtected`).
pub async fn action(context: &mut Context) -> Result<Response> {
    let _type = context.required_str("type", &WhiteList::new(&[TOTP]))?;
    let Some(user) = context.user.as_ref() else {
        return Err(Error::new(ErrorType::UserAuthenticatorNotFound));
    };
    let user_id = user.id.clone();
    let Some(authenticator) = user.authenticators.iter().find(|a| a.kind.as_deref() == Some(TOTP)) else {
        return Err(Error::new(ErrorType::UserAuthenticatorNotFound));
    };
    // `TOTP::isLastFactor()`: MFA has to be disabled first, so the account never reports more
    // protection than it enforces.
    if user.mfa == Some(true)
        && authenticator.verified == Some(true)
        && user.email_verification != Some(true)
        && user.phone_verification != Some(true)
    {
        return Err(Error::new(ErrorType::UserAuthenticatorLastFactor));
    }
    let authenticator_id = authenticator.id.clone();
    let db = context.db()?;
    db.delete_document("authenticators", &authenticator_id).await?;
    db.purge_cached_document("users", &user_id).await?;
    context.event_param("userId", user_id);
    Ok(context.no_content())
}
