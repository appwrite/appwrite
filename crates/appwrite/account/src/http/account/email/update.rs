//! `PATCH /v1/account/email`: `Modules/Account/Http/Account/Email/Update.php`.

use utopia_database::{Document, Value};
use utopia_emails::EmailValidator;
use utopia_http::Response;

use appwrite_core::database::users::{Metadata, check_email_policy, identity_email_taken, target_by_identifier};
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::Password;
use appwrite_core::{Error, ErrorType, Result};

use crate::changes::{change_address, check_current, first_password, first_password_policies, has_password};
use crate::http::account::updated;
use crate::{ACCOUNT, audit};

pub const ROUTE: Route = route!(
    PATCH "/v1/account/email",
    name: "updateEmail",
    sdk: "updateEmail",
    scopes: ACCOUNT,
    event: "users.[userId].update.email",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    action: action
);

/// `PATCH /v1/account/email`: the account's address, confirmed by its password (an account
/// without one, such as an anonymous one, sets its first password here). The new address is
/// unverified.
pub async fn action(context: &mut Context) -> Result<Response> {
    let email = context.required_str("email", &EmailValidator::default())?;
    let password = context.required_str("password", &Password::default())?;
    let Some(user) = context.user.clone() else {
        return Err(Error::new(ErrorType::UserNotFound));
    };
    check_current(&user, &password).await?;
    let first = !has_password(&user);
    let pwned = match first {
        true => first_password_policies(context, &user, &password, Some(&email), user.phone.as_deref()).await?,
        false => None,
    };
    context.state.hooks.password_validator(context, &password, Some(&user)).await?;

    let email = email.to_lowercase();
    let db = context.db()?;
    // A generic bad request, so existing accounts are not exposed.
    if identity_email_taken(&db, &email, Some(user.sequence)).await? {
        return Err(Error::new(ErrorType::GeneralBadRequest));
    }
    let Some(meta) = Metadata::parse(&email) else {
        return Err(Error::new(ErrorType::GeneralInvalidEmail));
    };
    check_email_policy(context, &meta)?;

    let mut updates = Document::default();
    updates.put("email", Value::from(email.as_str()));
    updates.put("emailVerification", Value::Bool(false));
    meta.apply(&mut updates);
    if first {
        first_password(context, &mut updates, &password, pwned).await?;
    }
    if db.authorization().skip(target_by_identifier(&db, &email)).await?.is_some() {
        return Err(Error::new(ErrorType::UserTargetAlreadyExists));
    }

    let user = match change_address(&db, &user, "email", &email, updates, first).await {
        Ok(Some(user)) => user,
        Ok(None) => return Err(Error::new(ErrorType::UserNotFound)),
        Err(e) if e.is_a(utopia_database::Kind::Duplicate) => return Err(Error::new(ErrorType::GeneralBadRequest)),
        Err(e) => return Err(e.into()),
    };
    updated(context, &user).await
}
