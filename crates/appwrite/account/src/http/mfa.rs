//! The account's multi-factor authentication.

use php_std::value as php;
use utopia_database::{Document, Value};
use utopia_http::Response;
use utopia_validators::object::{Boolean, WhiteList};

use appwrite_core::auth::backup_codes;
use appwrite_core::database::documents::{self, User};
use appwrite_core::platform::Context;
use appwrite_core::response::{MfaFactorsModel, MfaRecoveryCodesModel};
use appwrite_core::{Error, ErrorType, Result};

use super::account;

/// `Type::TOTP`.
const TOTP: &str = "totp";

/// PHP's truth of a stored address: set, and neither empty nor `"0"`.
fn set(address: &Option<String>) -> bool {
    address.as_deref().is_some_and(|address| !address.is_empty() && address != "0")
}

/// `PATCH /v1/account/mfa`. Turning off MFA that is in force needs a recent
/// challenge; turning it on gives the session the factors the account
/// already verified. Either way the user's MQTT connections are revoked.
pub async fn update(context: &mut Context) -> Result<Response> {
    let mfa = php::truthy(&context.required("mfa", &Boolean::STRICT)?);
    // PHP's action takes a `Document $session`: without one it fails.
    let Some(session) = context.session.clone() else {
        return Err(Error::internal("The request has no session"));
    };
    let enforced = context.user.as_ref().is_some_and(|user| user.minimum_factors() > 1);
    if !mfa && enforced && !session.challenge_recent() {
        return Err(Error::new(ErrorType::UserChallengeRequired));
    }
    let mut updates = Document::default();
    updates.put("mfa", Value::Bool(mfa));
    let user = account::update(context, updates).await?;

    if mfa {
        let mut factors = session.factors.clone();
        let totp = user.authenticators.iter().find(|authenticator| authenticator.kind.as_deref() == Some(TOTP));
        if totp.is_some_and(|totp| totp.verified == Some(true)) {
            factors.push(TOTP.to_owned());
        }
        if set(&user.email) && user.email_verification == Some(true) {
            factors.push("email".to_owned());
        }
        if set(&user.phone) && user.phone_verification == Some(true) {
            factors.push("phone".to_owned());
        }
        let mut unique: Vec<String> = Vec::with_capacity(factors.len());
        for factor in factors {
            if !unique.contains(&factor) {
                unique.push(factor);
            }
        }
        let mut updates = Document::default();
        updates.put("factors", documents::strings(&unique));
        context.db()?.update_document("sessions", &session.id, updates).await?;
    }

    context.mqtt_revoke(&user.id).await;
    Ok(account::updated(context, &user))
}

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

/// Stores the caller's new codes (the `encrypt` filter encrypts each one)
/// and names them in the event, which realtime leaves out.
async fn store_codes(context: &mut Context, codes: &[String]) -> Result<()> {
    let mut updates = Document::default();
    updates.put("mfaRecoveryCodes", documents::strings(codes));
    let user = account::update(context, updates).await?;
    context.event_param("userId", user.id);
    context.event_payload_sensitive(&MfaRecoveryCodesModel { recovery_codes: codes }, &["recoveryCodes"]);
    Ok(())
}

/// `POST /v1/account/mfa/recovery-codes`. Once MFA is in force, issuing the
/// codes needs a recent challenge, which a request without a session (an
/// account key) cannot have completed.
pub async fn create_recovery_codes(context: &mut Context) -> Result<Response> {
    let enforced = context.user.as_ref().is_some_and(|user| user.minimum_factors() > 1);
    if enforced && !context.session.as_ref().is_some_and(|session| session.challenge_recent()) {
        return Err(Error::new(ErrorType::UserChallengeRequired));
    }
    if context.user.as_ref().is_some_and(|user| !user.mfa_recovery_codes.is_empty()) {
        return Err(Error::new(ErrorType::UserRecoveryCodesAlreadyExists));
    }
    let codes = backup_codes()?;
    store_codes(context, &codes).await?;
    Ok(context.created(&MfaRecoveryCodesModel { recovery_codes: &codes }))
}

/// `PATCH /v1/account/mfa/recovery-codes`: regenerates the codes. The route
/// needs a recent MFA challenge (`mfaProtected`).
pub async fn update_recovery_codes(context: &mut Context) -> Result<Response> {
    if context.user.as_ref().is_none_or(|user| user.mfa_recovery_codes.is_empty()) {
        return Err(Error::new(ErrorType::UserRecoveryCodesNotFound));
    }
    let codes = backup_codes()?;
    store_codes(context, &codes).await?;
    Ok(context.ok(&MfaRecoveryCodesModel { recovery_codes: &codes }))
}

/// `DELETE /v1/account/mfa/authenticators/:type`. The route needs a recent
/// MFA challenge (`mfaProtected`).
pub async fn delete_authenticator(context: &mut Context) -> Result<Response> {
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
