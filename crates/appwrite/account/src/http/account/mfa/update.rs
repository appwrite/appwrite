//! `PATCH /v1/account/mfa`: `Modules/Account/Http/Account/MFA/Update.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account;
use crate::http::account::mfa::TOTP;
use crate::http::inputs::MfaEnabled;
use crate::{ACCOUNT, audit};

params! { Params {
    mfa: param!("mfa", MfaEnabled, "Enable or disable MFA."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/account/mfa",
    name: "updateMFA",
    sdk: "updateMFA",
    scopes: ACCOUNT,
    event: "users.[userId].update.mfa",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    summary: "Update MFA",
    description: "/docs/references/account/update-mfa.md",
    group: "mfa",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "user")],
    serve: Rust(action)
);

/// `PATCH /v1/account/mfa`. Turning off MFA that is in force needs a recent
/// challenge; turning it on gives the session the factors the account
/// already verified. Either way the user's MQTT connections are revoked.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    context.request_timestamp()?;
    let mfa = params.mfa;
    // The factors belong to a session, which a JWT without one does not name.
    let Some(session) = context.session().cloned() else {
        return Err(Error::new(ErrorType::UserUnauthorized));
    };
    let enforced = context.user().is_some_and(|user| user.minimum_factors() > 1);
    if !mfa && enforced && !session.challenge_recent() {
        return Err(Error::new(ErrorType::UserChallengeRequired));
    }
    let mut updates = Document::default();
    updates.put("mfa", Value::Bool(mfa));
    let user = account::update(context, updates).await?;

    if mfa {
        let mut factors = Vec::new();
        let totp = user.authenticators.iter().find(|authenticator| authenticator.kind.as_deref() == Some(TOTP));
        if totp.is_some_and(|totp| totp.verified == Some(true)) {
            factors.push(TOTP);
        }
        if set(&user.email) && user.email_verification == Some(true) {
            factors.push("email");
        }
        if set(&user.phone) && user.phone_verification == Some(true) {
            factors.push("phone");
        }
        let mut updates = Document::default();
        updates.put("factors", session.with_factors(&factors));
        context.db()?.update_document("sessions", &session.id, updates).await?;
    }

    context.mqtt_revoke(&user.id).await;
    account::updated(context, &user).await
}

/// PHP's truth of a stored address: set, and neither empty nor `"0"`.
fn set(address: &Option<String>) -> bool {
    address.as_deref().is_some_and(|address| !address.is_empty() && address != "0")
}
