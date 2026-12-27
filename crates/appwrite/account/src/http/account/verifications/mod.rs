//! The account's email and phone verifications.

pub mod email;
pub mod phone;

use utopia_database::Document;
use utopia_http::Response;

use appwrite_core::bus::events::EmailVerified;
use appwrite_core::database::documents::{Attributes, Token, User};
use appwrite_core::platform::ActionContext;
use appwrite_core::response::TokenModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::base::user_role;

/// Stores the email verification `token` under the user row lock an email change takes, while
/// the account still has `email` unverified (`Verifications/Email/Create.php:70-90`): the
/// stored token, or `USER_EMAIL_ALREADY_VERIFIED` / `USER_EMAIL_NOT_FOUND` as the account now
/// stands.
pub(crate) async fn issue(
    context: &mut ActionContext<'_>,
    user: &User,
    email: &str,
    token: Document,
) -> Result<Document> {
    context.authorization().add_role(&user_role(&user.id));
    let db = context.db()?;
    let unchecked = db.authorization();
    context.commit();
    let stored = unchecked
        .skip(Box::pin(db.with_transaction(|| {
            let db = db.clone();
            let id = user.id.clone();
            let email = email.to_owned();
            let token = token.clone();
            async move {
                let current = db.get_document("users", &id, Vec::new(), true).await?;
                if current.is_empty()
                    || current.boolean("emailVerification").unwrap_or(false)
                    || current.string_or_empty("email").to_lowercase() != email
                {
                    return Ok(None);
                }
                db.create_document("tokens", token).await.map(Some)
            }
        })))
        .await?;
    let Some(stored) = stored else {
        let current = unchecked.skip(db.get_document("users", &user.id, Vec::new(), false)).await?;
        if !current.is_empty() && current.boolean("emailVerification").unwrap_or(false) {
            return Err(Error::new(ErrorType::UserEmailAlreadyVerified));
        }
        return Err(Error::new(ErrorType::UserEmailNotFound));
    };
    db.purge_cached_document("users", &user.id).await?;
    Ok(stored)
}

/// The created (`201`) or redeemed (`200`) proof as the `token` model: `secret` replaces the
/// stored hash when given. The event payload shows the secret; the response shows it to keys
/// and privileged callers only.
pub(crate) fn respond(
    context: &mut ActionContext<'_>,
    token: &Document,
    secret: Option<&str>,
    phrase: &str,
    created: bool,
) -> Response {
    let token = Token::from(token);
    context.event_param("userId", token.user_id.clone());
    context.event_param("tokenId", token.id.clone());
    let payload = TokenModel { token: &token, secret, phrase, reveal: true, render: context.render() };
    context.event_payload_sensitive(&payload, &["secret"]);
    let model = TokenModel { token: &token, secret, phrase, reveal: false, render: context.render() };
    if created { context.created(&model) } else { context.ok(&model) }
}

/// Redeems a verification of `kind` (the email link's or code's, or the SMS code's) of
/// `user_id` that `secret` proves (`Verifications/Email/Update.php:93-140`): the token is spent
/// and the address's `verification` flag set under the user row lock an address change takes,
/// which deletes the tokens sent to the old address. An unknown account answers like a wrong
/// secret. Returns the token as it was stored; the account becomes the request's user.
pub(crate) async fn redeem(
    context: &mut ActionContext<'_>,
    user_id: &str,
    kind: i64,
    secret: &str,
    verification: &'static str,
) -> Result<Document> {
    let db = context.db()?;
    let unchecked = db.authorization();
    let profile = unchecked.skip(db.get_document("users", user_id, Vec::new(), false)).await?;
    if profile.is_empty() {
        return Err(Error::new(ErrorType::UserInvalidToken));
    }
    let Some(verified) = crate::base::token_verify_of(&profile, Some(kind), secret) else {
        return Err(Error::new(ErrorType::UserInvalidToken));
    };
    context.authorization().add_role(&user_role(profile.id()));
    let token = db.get_document("tokens", verified.id(), Vec::new(), false).await?;
    context.commit();
    let updated = Box::pin(db.with_transaction(|| {
        let db = db.clone();
        let unchecked = unchecked.clone();
        let id = profile.id().to_owned();
        let token_id = verified.id().to_owned();
        async move {
            let locked = unchecked.skip(db.get_document("users", &id, Vec::new(), true)).await?;
            if !db.delete_document("tokens", &token_id).await? {
                return Ok(None);
            }
            let mut updates = Document::default();
            updates.put(verification, utopia_database::Value::Bool(true));
            let updated = db.update_document("users", &id, updates).await?;
            Ok(Some((updated, locked.boolean(verification).unwrap_or(false))))
        }
    }))
    .await?;
    let Some((updated, was_verified)) = updated else {
        return Err(Error::new(ErrorType::UserInvalidToken));
    };
    let user = User::from(&updated);
    db.purge_cached_document("users", &user.id).await?;
    if verification == "emailVerification" && !was_verified {
        context.dispatch(&EmailVerified { user: user.clone() }).await;
    }
    context.events().actor = Some(user.message_payload());
    context.set_user(user);
    Ok(token)
}
