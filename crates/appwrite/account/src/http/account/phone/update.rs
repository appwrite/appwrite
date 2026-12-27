//! `PATCH /v1/account/phone`: `Modules/Account/Http/Account/Phone/Update.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::database::users::target_by_identifier;
use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::changes::{change_address, check_current, first_password, first_password_policies, has_password};
use crate::http::account::updated;
use crate::http::inputs::{PasswordInput, PhoneInput};
use crate::{ACCOUNT, audit};

params! { Params {
    phone: param!("phone", PhoneInput, "Phone number. Format this number with a leading '+' and a country code, e.g., +16175551212."),
    password: param!("password", PasswordInput, "User password. Must be at least 8 chars."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/account/phone",
    name: "updatePhone",
    sdk: "updatePhone",
    scopes: ACCOUNT,
    event: "users.[userId].update.phone",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    summary: "Update phone",
    description: "/docs/references/account/update-phone.md",
    group: "account",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "user")],
    serve: Rust(action)
);

/// `PATCH /v1/account/phone`: the account's number, confirmed by its password (an account
/// without one sets its first password here). The new number is unverified.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let phone = params.phone;
    let password = params.password;
    let Some(user) = context.user().cloned() else {
        return Err(Error::new(ErrorType::UserNotFound));
    };
    check_current(context, &user, &password).await?;
    let first = !has_password(&user);
    let pwned = match first {
        true => first_password_policies(context, &user, &password, user.email.as_deref(), Some(&phone)).await?,
        false => None,
    };
    context.validate_password(&password, Some(&user)).await?;

    let db = context.db()?;
    if db.authorization().skip(target_by_identifier(&db, &phone, Some(&user.sequence))).await?.is_some() {
        return Err(Error::new(ErrorType::UserTargetAlreadyExists));
    }
    let mut updates = Document::default();
    updates.put("phone", Value::from(phone.as_str()));
    updates.put("phoneVerification", Value::Bool(false));
    if first {
        first_password(context, &mut updates, &password, pwned).await?;
    }

    context.commit();
    let user = match change_address(&db, &user, &password, "phone", &phone, updates, first).await {
        Ok(user) => user?,
        Err(e) if e.is_a(utopia_database::Kind::Duplicate) => {
            return Err(Error::new(ErrorType::UserPhoneAlreadyExists));
        }
        Err(e) => return Err(e.into()),
    };
    updated(context, &user).await
}
