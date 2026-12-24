//! `PUT /v1/account/mfa/authenticators/:type`: `Modules/Account/Http/Account/MFA/Authenticators/Update.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::auth::totp;
use appwrite_core::params;
use appwrite_core::platform::params::RequiredText;
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::mfa::TOTP;
use crate::http::account::updated;
use crate::http::inputs::AuthenticatorType;
use crate::{ACCOUNT, audit};

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 10, 3600).everyone()];

params! { Params {
    kind: param!("type", AuthenticatorType, "Type of authenticator."),
    otp: param!("otp", RequiredText(256), "Valid verification token."),
} }

pub const ROUTE: Route = route!(
    PUT "/v1/account/mfa/authenticators/:type",
    name: "updateMFAAuthenticator",
    sdk: "updateMfaAuthenticator",
    scopes: ACCOUNT,
    event: "users.[userId].update.mfa",
    audit: audit("user.update", "user/{response.$id}"),
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    summary: "Update authenticator (confirmation)",
    description: "/docs/references/account/update-mfa-authenticator.md",
    group: "mfa",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "user")],
    sdk_current: "updateMFAAuthenticator",
    sdk_aliases: &[("updateMfaAuthenticator", "1.8.0")],
    serve: Rust(action)
);

/// `PUT /v1/account/mfa/authenticators/:type`: a code of the new authenticator verifies it.
/// The code is spent, and the session gains the factor.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let kind = params.kind;
    let otp = params.otp;
    let Some(user) = context.user().cloned() else {
        return Err(Error::new(ErrorType::UserAuthenticatorNotFound));
    };
    let Some(authenticator) = user.authenticators.iter().find(|a| a.kind.as_deref() == Some(TOTP)) else {
        return Err(Error::new(ErrorType::UserAuthenticatorNotFound));
    };
    if authenticator.verified == Some(true) {
        return Err(Error::new(ErrorType::UserAuthenticatorAlreadyVerified));
    }
    // PHP's action takes a `Document $session`: without one it fails, here before the code is
    // spent.
    let Some(session) = context.session().cloned() else {
        return Err(Error::internal("The request has no session"));
    };
    let db = context.db()?;
    let Some(step) = totp::step(&db, &user, &otp, true).await? else {
        return Err(Error::new(ErrorType::UserInvalidToken));
    };
    // Spent, so the enrolment code can't also complete an MFA challenge within its step.
    let id = authenticator.id.clone();
    context.commit();
    let spent = Box::pin(db.with_transaction(|| {
        let db = db.clone();
        let user = user.clone();
        let id = id.clone();
        async move {
            if !totp::spend(&db, &user, step, true).await? {
                return Ok(false);
            }
            let mut updates = Document::default();
            updates.put("verified", Value::Bool(true));
            db.update_document("authenticators", &id, updates).await?;
            Ok(true)
        }
    }))
    .await?;
    if !spent {
        return Err(Error::new(ErrorType::UserInvalidToken));
    }
    db.purge_cached_document("users", &user.id).await?;

    let mut updates = Document::default();
    updates.put("factors", session.with_factors(&[&kind]));
    db.update_document("sessions", &session.id, updates).await?;
    // A session left short of factors no longer authorizes its MQTT connections.
    context.mqtt_revoke(&user.id).await;
    context.event_param("userId", user.id.clone());
    updated(context, &user).await
}
