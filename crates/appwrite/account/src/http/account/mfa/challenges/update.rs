//! `PUT /v1/account/mfa/challenges`: `Modules/Account/Http/Account/MFA/Challenges/Update.php`.

use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::auth::totp;
use appwrite_core::database::documents::Attributes;
use appwrite_core::params;
use appwrite_core::platform::params::RequiredText;
use appwrite_core::platform::{ActionContext, Impersonation, Labels, Limit, Part, Route};
use appwrite_core::response::{SESSION_SENSITIVE, SessionModel};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::mfa::challenges::{RECOVERY_CODE, check_enabled};
use crate::{ACCOUNT, GROUPS_MFA, audit};

const LIMITS: &[Limit] =
    &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("challengeId")], 10, 3600).everyone()];

/// The transaction's error when the challenge, code or step was claimed by another request.
const LOST: &str = "The challenge was claimed by another request";

fn lost() -> utopia_database::Error {
    utopia_database::Error::new(utopia_database::Kind::Exception, LOST)
}

params! { Params {
    challenge_id: param!("challengeId", RequiredText(256), "ID of the challenge."),
    otp: param!("otp", RequiredText(256), "Valid verification token."),
} }

pub const ROUTE: Route = route!(
    PUT "/v1/account/mfa/challenges",
    aliases: &["/v1/account/mfa/challenge"],
    name: "updateMFAChallenge",
    sdk: "updateMfaChallenge",
    scopes: ACCOUNT,
    event: "users.[userId].sessions.[sessionId].create",
    audit: audit("challenges.update", "user/{response.userId}"),
    groups: GROUPS_MFA,
    labels: Labels { abuse: LIMITS, impersonation: Some(Impersonation::Allow), ..Labels::NONE },
    dry_run: true,
    summary: "Update MFA challenge (confirmation)",
    description: "/docs/references/account/update-mfa-challenge.md",
    group: "mfa",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "session")],
    sdk_current: "updateMFAChallenge",
    sdk_aliases: &[("updateMfaChallenge", "1.8.0")],
    serve: Rust(action)
);

/// `PUT /v1/account/mfa/challenges`: `otp` completes the challenge. The challenge, a TOTP
/// code's time step and a recovery code are each spent, and the session gains the factor.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let challenge_id = params.challenge_id;
    let otp = params.otp;
    let db = context.db()?;
    let challenge = db.get_document("challenges", &challenge_id, Vec::new(), false).await?;
    if challenge.is_empty() {
        return Err(Error::new(ErrorType::UserInvalidToken));
    }
    if challenge.datetime("expire").is_none_or(|expire| expire < Timestamp::now()) {
        return Err(Error::new(ErrorType::UserInvalidToken));
    }
    let kind = challenge.string_or_empty("type");
    // The current policy, so disabling a factor also voids the challenges still open.
    check_enabled(context, &kind)?;
    let Some(user) = context.user().cloned() else {
        return Err(Error::new(ErrorType::UserInvalidToken));
    };
    // PHP's action takes a `Document $session`: without one it fails, here before anything is
    // spent.
    let Some(mut session) = context.session().cloned() else {
        return Err(Error::internal("The request has no session"));
    };
    let step = match kind.as_str() {
        totp::TOTP => totp::step(&db, &user, &otp, false).await?,
        _ => None,
    };
    let code_matches = || challenge.string("code").is_some_and(|code| appwrite_core::auth::hash_equals(&code, &otp));
    let success = match kind.as_str() {
        totp::TOTP => step.is_some(),
        "phone" | "email" | "custom" => code_matches(),
        RECOVERY_CODE => user.mfa_recovery_codes.contains(&otp),
        _ => false,
    };
    if !success {
        return Err(Error::new(ErrorType::UserInvalidToken));
    }

    // Under the user row lock an address change takes, which deletes the challenges sent to the
    // old address.
    context.commit();
    let claimed = Box::pin(db.with_transaction(|| {
        let db = db.clone();
        let user = user.clone();
        let challenge_id = challenge_id.clone();
        let kind = kind.clone();
        let otp = otp.clone();
        async move {
            let locked = db.get_document("users", &user.id, Vec::new(), true).await?;
            // Single-use: removed from the locked row, so concurrent confirmations can't both
            // redeem it.
            if kind == RECOVERY_CODE {
                let left = remaining_codes(&locked, &otp).ok_or_else(lost)?;
                let mut updates = Document::default();
                updates.put("mfaRecoveryCodes", left);
                db.update_document("users", &user.id, updates).await?;
            }
            // Single-use: the code's step is spent, so no other challenge or session redeems it.
            if let Some(step) = step
                && !totp::spend(&db, &user, step, false).await?
            {
                return Err(lost());
            }
            // Lost to a concurrent confirmation: the error rolls back the code or step spent above.
            if !db.delete_document("challenges", &challenge_id).await? {
                return Err(lost());
            }
            Ok(())
        }
    }))
    .await;
    match claimed {
        Ok(()) => {}
        Err(error) if error.message() == LOST => return Err(Error::new(ErrorType::UserInvalidToken)),
        Err(error) => return Err(error.into()),
    }
    db.purge_cached_document("users", &user.id).await?;

    let factors = session.with_factors(&[&kind]);
    if !session.factors.contains(&kind) {
        session.factors.push(kind);
    }
    let now = Timestamp::now();
    session.mfa_updated_at = Some(now);
    let mut updates = Document::default();
    updates.put("factors", factors);
    updates.put("mfaUpdatedAt", now.into());
    db.update_document("sessions", &session.id, updates).await?;

    context.event_param("userId", user.id.clone());
    context.event_param("sessionId", session.id.clone());
    let model = SessionModel {
        session: &session,
        user_name: user.name.as_deref().unwrap_or(""),
        country_name: "",
        current: false,
        secret: None,
        render: context.render(),
        attributes: context.session_attributes(),
    };
    context.event_payload_sensitive(&model, SESSION_SENSITIVE);
    Ok(context.ok(&model))
}

fn remaining_codes(locked: &Document, code: &str) -> Option<Value> {
    let Value::Array(codes) = locked.get("mfaRecoveryCodes")? else { return None };
    let used = Value::from(code);
    if !codes.values().any(|v| v == &used) {
        return None;
    }
    // The decrypt filter returns false for an unreadable entry. Omit it when saving the remaining codes.
    let remaining = codes.values().filter(|v| *v != &used && !matches!(v, Value::Bool(false)));
    Some(utopia_database::value::list(remaining.cloned()))
}

#[test]
fn removing_a_code_keeps_the_other_bytes() {
    use utopia_database::value::{Str, list};

    let binary = Value::Str(Str::copy_from(b"x\xff"));
    let mut row = Document::default();
    row.put("mfaRecoveryCodes", list([Value::Bool(false), binary.clone(), "used".into(), "other".into()]));
    assert_eq!(remaining_codes(&row, "used"), Some(list([binary, "other".into()])));
    assert!(remaining_codes(&row, "absent").is_none());
    row.put("mfaRecoveryCodes", list([Value::Bool(false), "used".into()]));
    assert_eq!(remaining_codes(&row, "used"), Some(list([])));
}
