//! `DELETE /v1/users/:userId/mfa/authenticators/:type`: `Modules/Users/Http/Users/MFA/Authenticators/Delete.php`.

use utopia_http::Response;
use utopia_validators::object::WhiteList;

use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::base;
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    DELETE "/v1/users/:userId/mfa/authenticators/:type",
    name: "deleteUserMFAAuthenticator",
    sdk: "deleteMFAAuthenticator",
    scopes: WRITE,
    event: "users.[userId].delete.mfa",
    audit: audit("user.update", "user/{request.userId}"),
    dry_run: true,
    action: action
);

/// `DELETE /v1/users/:userId/mfa/authenticators/:type`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let _type = context.required_str("type", &WhiteList::new(&["totp"]))?;
    let user = base::user_for_change(context, &user_id, &[base::AUTHENTICATORS]).await?;
    let Some(authenticator) = user.authenticators.iter().find(|a| a.kind.as_deref() == Some("totp")).cloned() else {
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
    let db = context.db()?;
    db.delete_document("authenticators", &authenticator.id).await?;
    db.purge_cached_document("users", &user.id).await?;
    context.event_param("userId", user.id.clone());
    Ok(context.no_content())
}
