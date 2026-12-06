//! `PUT /v1/account/mfa/challenges`: `Modules/Account/Http/Account/MFA/Challenges/Update.php`.

use utopia_database::Document;
use utopia_database::datetime::Timestamp;
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::auth::totp;
use appwrite_core::database::documents::{self, Attributes};
use appwrite_core::platform::{Context, Impersonation, Labels, Limit, Part, Route};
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
    action: action
);

/// `PUT /v1/account/mfa/challenges`: `otp` completes the challenge. The challenge, a TOTP
/// code's time step and a recovery code are each spent, and the session gains the factor.
pub async fn action(context: &mut Context) -> Result<Response> {
    let challenge_id = context.optional_str("challengeId", "", &Text::new(256))?.unwrap_or_default();
    let otp = context.optional_str("otp", "", &Text::new(256))?.unwrap_or_default();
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
    let Some(user) = context.user.clone() else {
        return Err(Error::new(ErrorType::UserInvalidToken));
    };
    // PHP's action takes a `Document $session`: without one it fails, here before anything is
    // spent.
    let Some(mut session) = context.session.clone() else {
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
                let codes = locked.strings("mfaRecoveryCodes");
                if !codes.contains(&otp) {
                    return Err(lost());
                }
                let left: Vec<String> = codes.into_iter().filter(|code| *code != otp).collect();
                let mut updates = Document::default();
                updates.put("mfaRecoveryCodes", documents::strings(&left));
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

    if !session.factors.contains(&kind) {
        session.factors.push(kind);
    }
    let now = Timestamp::now();
    session.mfa_updated_at = Some(now);
    let mut updates = Document::default();
    updates.put("factors", documents::strings(&session.factors));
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
        attributes: context.state.hooks.session_attributes(context),
    };
    context.event_payload_sensitive(&model, SESSION_SENSITIVE);
    Ok(context.ok(&model))
}
