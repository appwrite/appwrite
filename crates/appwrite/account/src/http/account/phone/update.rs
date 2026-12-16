//! `PATCH /v1/account/phone`: `Modules/Account/Http/Account/Phone/Update.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::database::users::target_by_identifier;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::{Password, Phone};
use appwrite_core::{Error, ErrorType, Result};

use crate::changes::{change_address, check_current, first_password, first_password_policies, has_password};
use crate::http::account::updated;
use crate::{ACCOUNT, audit};

pub const ROUTE: Route = route!(
    PATCH "/v1/account/phone",
    name: "updatePhone",
    sdk: "updatePhone",
    scopes: ACCOUNT,
    event: "users.[userId].update.phone",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    action: action
);

/// `PATCH /v1/account/phone`: the account's number, confirmed by its password (an account
/// without one sets its first password here). The new number is unverified.
pub async fn action(context: &mut Context) -> Result<Response> {
    let phone = context.required_str("phone", &Phone::default())?;
    let password = context.required_str("password", &Password::default())?;
    let Some(user) = context.user.clone() else {
        return Err(Error::new(ErrorType::UserNotFound));
    };
    check_current(&user, &password).await?;
    let first = !has_password(&user);
    let pwned = match first {
        true => first_password_policies(context, &user, &password, user.email.as_deref(), Some(&phone)).await?,
        false => None,
    };
    context.state.hooks.password_validator(context, &password, Some(&user)).await?;

    let db = context.db()?;
    if db.authorization().skip(target_by_identifier(&db, &phone)).await?.is_some() {
        return Err(Error::new(ErrorType::UserTargetAlreadyExists));
    }
    let mut updates = Document::default();
    updates.put("phone", Value::from(phone.as_str()));
    updates.put("phoneVerification", Value::Bool(false));
    if first {
        first_password(context, &mut updates, &password, pwned).await?;
    }

    let user = match change_address(&db, &user, "phone", &phone, updates, first).await {
        Ok(Some(user)) => user,
        Ok(None) => return Err(Error::new(ErrorType::UserNotFound)),
        Err(e) if e.is_a(utopia_database::Kind::Duplicate) => {
            return Err(Error::new(ErrorType::UserPhoneAlreadyExists));
        }
        Err(e) => return Err(e.into()),
    };
    updated(context, &user).await
}
