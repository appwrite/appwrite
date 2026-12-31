//! The account's password recovery, by an emailed link or code.

pub mod create;
pub mod otp;
pub mod update;

use utopia_database::{Document, Query, Value};
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::bus::events::EmailVerified;
use appwrite_core::database::documents::{self, Attributes, Token, User};
use appwrite_core::database::reported;
use appwrite_core::database::unique_id;
use appwrite_core::platform::ActionContext;
use appwrite_core::response::TokenModel;

use crate::base::{hides_token_secret, owner_permissions, token_document};

/// A recovery token, stored (`Recovery/Create.php:89-147`).
pub(crate) struct Issued {
    pub token: Document,
    /// The account the address belongs to, when one does and may recover it: only then is
    /// anything sent.
    pub profile: Option<User>,
    /// The account's ID, or a throwaway one.
    pub user_id: String,
}

/// Stores a recovery token of `kind` (its secret's `hash`, expiring at `expire`) for the
/// account of `email`. The token is stored under the user row lock an email change takes,
/// while the account still has the address and is not blocked. Otherwise a token of a
/// throwaway account is stored and deleted, so the answer looks and costs the same and
/// nothing may be sent.
pub(crate) async fn issue(
    context: &mut ActionContext<'_>,
    email: &str,
    kind: i64,
    hash: &str,
    expire: Value,
) -> Result<Issued> {
    let db = context.db()?;
    let found = db.find_one("users", vec![Query::equal("email", [email])]).await?;
    let deliverable = !found.is_empty() && found.boolean("status") != Some(false);
    let (user_id, internal) = match deliverable {
        true => (found.id().to_owned(), documents::internal_id(&found.sequence_text())),
        false => (unique_id(), Value::from(unique_id().as_str())),
    };
    let token = token_document(context, &user_id, internal, kind, hash, expire);
    let unchecked = db.authorization();
    context.commit();
    let created = match deliverable {
        true => {
            unchecked
                .skip(Box::pin(db.with_transaction(|| {
                    let db = db.clone();
                    let id = found.id().to_owned();
                    let email = email.to_owned();
                    let token = token.clone();
                    async move {
                        let current = db.get_document("users", &id, Vec::new(), true).await?;
                        if current.is_empty()
                            || current.boolean("status") == Some(false)
                            || current.string_or_empty("email").to_lowercase() != email
                        {
                            return Ok(None);
                        }
                        db.create_document("tokens", token).await.map(Some)
                    }
                })))
                .await?
        }
        false => None,
    };
    let (stored, profile, user_id) = match created {
        Some(stored) => {
            db.purge_cached_document("users", found.id()).await?;
            (stored, Some(User::from(&found)), user_id)
        }
        None => {
            let mut token = token;
            let user_id = if deliverable {
                // The account moved off the address or was blocked since it was read.
                let dummy = unique_id();
                token.put("userId", Value::from(dummy.as_str()));
                token.put("userInternalId", Value::from(unique_id().as_str()));
                token.put("$permissions", owner_permissions(&dummy));
                user_id
            } else {
                user_id
            };
            let stored = unchecked.skip(db.create_document("tokens", token)).await?;
            unchecked.skip(db.delete_document("tokens", stored.id())).await?;
            (stored, None, user_id)
        }
    };
    Ok(Issued { token: stored, profile, user_id })
}

/// The created recovery token (`201`, `token` model), its secret in the event payload. The
/// secret is shown to API keys that can mint tokens (`users.write`), and only an API key learns
/// the account: anyone else gets the token's ID as `userId`, which the update resolves back.
pub(crate) fn respond(context: &mut ActionContext<'_>, issued: &Issued, secret: &str, phrase: &str) -> Response {
    let mut token = Token::from(&issued.token);
    context.event_param("userId", issued.user_id.clone());
    context.event_param("tokenId", token.id.clone());
    context.events().actor = Some(issued.profile.clone().unwrap_or_default().message_payload());
    let payload = TokenModel { token: &token, secret: Some(secret), phrase, reveal: true, render: context.render() };
    context.event_payload_sensitive(&payload, &["secret"]);
    let secret = if hides_token_secret(context) { "" } else { secret };
    context.events().audit_resource = Some(format!("user/{}", issued.user_id));
    if !context.has_api_key() {
        token.user_id = token.id.clone();
    }
    context.created(&TokenModel {
        token: &token,
        secret: Some(secret),
        phrase,
        reveal: false,
        render: context.render(),
    })
}

/// The new password a recovery token proves the right to set (`Recovery/Update.php:105-230`).
/// The token is spent under the user row lock, with the account's other recovery tokens.
/// Recovery proves an address that was unverified, so unless MFA guards the account whoever
/// registered it keeps no other way in, and the address is verified. Returns the token as it
/// was stored; the account becomes the request's user.
pub(crate) async fn reset(
    context: &mut ActionContext<'_>,
    profile: Document,
    verified: Document,
    password: &str,
) -> Result<Document> {
    use appwrite_core::auth::proofs;
    use appwrite_core::validators::personal_data_ok;
    use appwrite_core::{Error, ErrorType};
    use utopia_database::datetime::Timestamp;

    let user = User::from(&profile);
    if context.project().auth_bool("personalDataCheck", false)
        && !personal_data_ok(
            Some(password),
            &user.id,
            user.email.as_deref(),
            user.name.as_deref(),
            user.phone.as_deref(),
            false,
            &context.project().auth_strings("personalDataDenyList"),
        )
    {
        return Err(Error::new(ErrorType::UserPasswordPersonalData));
    }
    context.authorization().add_role(&crate::base::user_role(&user.id));
    let new_password = proofs::hash_password(password.to_owned()).await?;
    let limit = context.project().auth_int("passwordHistory", 0);
    if limit > 0 {
        let proof = proofs::proof();
        let kind = user.hash.clone().unwrap_or_else(|| proof.name().to_owned());
        let options = user.hash_options.clone().unwrap_or_else(|| serde_json::json!({}));
        if proofs::in_history(proofs::user_hash(&kind, &options)?, password.to_owned(), user.history_strings()).await? {
            return Err(Error::new(ErrorType::UserPasswordRecentlyUsed));
        }
    }
    let pwned = crate::changes::pwned(context, password).await?;
    // The request's user, as PHP's hook gets it (`Recovery/Update.php` passes `&$user`).
    let requester = context.user().cloned();
    context.validate_password(password, requester.as_ref()).await?;

    let proof = proofs::proof();
    let mut updates = Document::default();
    updates.put("password", Value::from(new_password.as_str()));
    user.update_history(&mut updates, &new_password, limit);
    updates.put("passwordPwned", pwned.map(Value::Bool).unwrap_or(Value::Null));
    updates.put("passwordUpdate", Timestamp::now().into());
    updates.put("reset", Value::Bool(false));
    updates.put("hash", Value::from(proof.name()));
    updates.put("hashOptions", proofs::hash_options(proof.as_ref()));

    let db = context.db()?;
    let console = context.project().is_console();
    let invalidate = context.project().auth_bool("invalidateSessions", true);
    context.commit();
    let spent = Box::pin(reported(db.with_transaction(|| {
        let db = db.clone();
        let user = user.clone();
        let token_id = verified.id().to_owned();
        let mut updates = updates.clone();
        async move {
            let unchecked = db.authorization();
            let document = db.get_document("tokens", &token_id, Vec::new(), false).await?;
            if !db.delete_document("tokens", &token_id).await? {
                return Ok(None);
            }
            // MFA in force is left alone, so the new password still needs the second factor.
            let locked = unchecked.skip(db.get_document("users", &user.id, Vec::new(), true)).await?;
            let guarded = User::from(&locked).minimum_factors() > 1;
            let mut claimed = false;
            if !locked.boolean("emailVerification").unwrap_or(false) && !guarded {
                let mut revoked = user.clone();
                unchecked.skip(revoked.revoke_credentials(&db, console, "email")).await?;
                claimed = true;
            }
            crate::changes::delete_recovery_tokens(&db, &user.sequence).await?;
            if !guarded {
                updates.put("emailVerification", Value::Bool(true));
            }
            if invalidate {
                crate::changes::invalidate_authentication(&db, &user, None).await?;
            }
            db.update_document("users", &user.id, updates).await?;
            Ok(Some((document, claimed)))
        }
    })))
    .await?;
    let Some((document, claimed)) = spent else {
        return Err(Error::new(ErrorType::UserInvalidToken));
    };

    let stored = db.get_document("users", &user.id, Vec::new(), false).await?;
    let mut fresh = User::from(&stored);
    fresh.sessions = user.sessions.clone();
    reported(db.purge_cached_document("users", &fresh.id)).await?;
    if claimed {
        // The recovery verified the address it claimed the account with.
        context.dispatch(&EmailVerified { user: fresh.clone() }).await;
    }
    context.mqtt_revoke(&fresh.id).await;
    if claimed {
        // Before the request's own event, which would reach the registrant with the claimant's data.
        context.realtime_sessions_deleted(&fresh.id).await;
    }
    context.events().actor = Some(fresh.message_payload());
    context.set_user(fresh);
    Ok(document)
}

/// The spent recovery token (`200`, `token` model as stored), in the event payload too.
pub(crate) fn reset_response(context: &mut ActionContext<'_>, user_id: &str, token: &Document) -> Response {
    let token = Token::from(token);
    context.event_param("userId", user_id.to_owned());
    context.event_param("tokenId", token.id.clone());
    let payload = TokenModel { token: &token, secret: None, phrase: "", reveal: true, render: context.render() };
    context.event_payload_sensitive(&payload, &["secret"]);
    context.ok(&TokenModel { token: &token, secret: None, phrase: "", reveal: false, render: context.render() })
}
