//! `PATCH /v1/account/email`: `Modules/Account/Http/Account/Email/Update.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::database::users::{Metadata, identity_email_taken, target_by_identifier};
use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::changes::{change_address, check_current, first_password, first_password_policies, has_password};
use crate::http::account::updated;
use crate::http::inputs::{EmailInput, PasswordInput};
use crate::{ACCOUNT, audit};

params! { Params {
    email: param!("email", EmailInput, "User email."),
    password: param!("password", PasswordInput, "User password. Must be at least 8 chars."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/account/email",
    name: "updateEmail",
    sdk: "updateEmail",
    scopes: ACCOUNT,
    event: "users.[userId].update.email",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    summary: "Update email",
    description: "/docs/references/account/update-email.md",
    group: "account",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "user")],
    serve: Rust(action)
);

/// `PATCH /v1/account/email`: the account's address, confirmed by its password (an account
/// without one, such as an anonymous one, sets its first password here). The new address is
/// unverified.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    context.request_timestamp()?;
    let email = params.email;
    let password = params.password;
    let Some(user) = context.user().cloned() else {
        return Err(Error::new(ErrorType::UserNotFound));
    };
    check_current(context, &user, &password).await?;
    let first = !has_password(&user);
    let pwned = match first {
        true => first_password_policies(context, &user, &password, Some(&email), user.phone.as_deref()).await?,
        false => None,
    };
    context.validate_password(&password, Some(&user)).await?;

    let email = email.to_lowercase();
    let db = context.db()?;
    // A generic bad request, so existing accounts are not exposed.
    if identity_email_taken(&db, &email, Some(&user.sequence)).await? {
        return Err(Error::new(ErrorType::GeneralBadRequest));
    }
    let Some(meta) = Metadata::parse(&email) else {
        return Err(Error::new(ErrorType::GeneralInvalidEmail));
    };
    context.check_email_policy(&email, &meta).await?;

    let mut updates = Document::default();
    updates.put("email", Value::from(email.as_str()));
    updates.put("emailVerification", Value::Bool(false));
    meta.apply(&mut updates);
    if first {
        first_password(context, &mut updates, &password, pwned).await?;
    }
    if db.authorization().skip(target_by_identifier(&db, &email, Some(&user.sequence))).await?.is_some() {
        return Err(Error::new(ErrorType::UserTargetAlreadyExists));
    }

    context.commit();
    let user = match change_address(&db, &user, &password, "email", &email, updates, first).await {
        Ok(user) => user?,
        Err(e) if e.is_a(utopia_database::Kind::Duplicate) => return Err(Error::new(ErrorType::GeneralBadRequest)),
        Err(e) => return Err(e.into()),
    };
    updated(context, &user).await
}
