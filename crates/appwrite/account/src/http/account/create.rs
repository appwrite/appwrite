//! `POST /v1/account`: `Modules/Account/Http/Account/Create.php`.

use serde_json::Value;
use utopia_database::Value as DbValue;
use utopia_database::datetime::Timestamp;
use utopia_http::Response;

use appwrite_core::auth::proofs;
use appwrite_core::database::documents::{self, User};
use appwrite_core::database::users::{Metadata, identity_email_taken};
use appwrite_core::params;
use appwrite_core::platform::params::Text;
use appwrite_core::platform::{ActionContext, Authentication, Labels, Limit, Part, Route};
use appwrite_core::response::AccountModel;
use appwrite_core::validators::personal_data_ok;
use appwrite_core::{Error, ErrorType, Result};

use crate::base::{new_user, store_target, store_user, user_role};
use crate::http::inputs::{EmailInput, NewPassword, NewUserId};
use crate::{GROUPS_AUTH, SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[
    // Every alias of one inbox counts as its canonical address, so one inbox cannot open an account per alias
    Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("email")], 10, 3600),
    Limit::attempts(&[Part::Url, Part::Ip], 10, 3600),
];

params! { Params {
    user_id: param!("userId", NewUserId, "User ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    email: param!("email", EmailInput, "User email."),
    password: param!("password", NewPassword, "New user password. Must be between 8 and 256 chars."),
    name: param!("name", Text(128, ""), "User name. Max length: 128 chars."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/account",
    name: "create",
    sdk: "create",
    scopes: SESSIONS_WRITE,
    audit: audit("user.create", "user/{response.$id}"),
    groups: GROUPS_AUTH,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::EmailPassword), log_refusals: true, ..Labels::NONE },
    dry_run: true,
    summary: "Create account",
    description: "/docs/references/account/create.md",
    group: "account",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "user")],
    serve: Rust(action)
);

/// `POST /v1/account`: a new account with an email and a password. The
/// request's user becomes the account (no session is created).
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let user_id = params.user_id;
    let email = params.email;
    let password = params.password;
    let name = params.name;
    let email = email.to_lowercase();

    if context.project().is_console() {
        let emails = &context.project().auth_whitelist_emails;
        if !emails.is_empty() && !whitelisted(emails, &email) {
            return Err(Error::new(ErrorType::UserEmailNotWhitelisted));
        }
        let ips = &context.project().auth_whitelist_ips;
        if !ips.is_empty() && !ips.iter().any(|ip| ip == context.ip()) {
            return Err(Error::new(ErrorType::UserIpNotWhitelisted));
        }
    }
    context.check_user_limit(true).await?;
    let db = context.db()?;
    // A generic bad request, so existing accounts are not exposed.
    if identity_email_taken(&db, &email, None).await? {
        return Err(Error::new(ErrorType::GeneralBadRequest));
    }
    if context.project().auth_bool("personalDataCheck", false)
        && !personal_data_ok(
            Some(&password),
            &user_id,
            Some(&email),
            Some(&name),
            None,
            false,
            &context.project().auth_strings("personalDataDenyList"),
        )
    {
        return Err(Error::new(ErrorType::UserPasswordPersonalData));
    }
    // `null` when the policy did not look, `false` when it looked and found nothing.
    let policy = context.project().auth("passwordPwned").cloned().unwrap_or(Value::Null);
    let password_pwned = match policy.get("enabled").map(php_std::value::truthy).unwrap_or(true) {
        true => Some(context.is_pwned(&password).await?),
        false => None,
    };
    if password_pwned == Some(true) && policy.get("users").map(php_std::value::truthy).unwrap_or(false) {
        return Err(Error::new(ErrorType::UserPasswordPwned));
    }
    context.validate_password(&password, None).await?;

    let history = context.project().auth_int("passwordHistory", 0);
    let hash = proofs::hash_password(password).await?;
    let Some(meta) = Metadata::parse(&email) else {
        return Err(Error::new(ErrorType::GeneralInvalidEmail));
    };
    context.check_email_policy(&email, &meta).await?;

    let user_id = if user_id == "unique()" { appwrite_core::database::unique_id() } else { user_id };
    let proof = proofs::proof();
    let now = DbValue::from(Timestamp::now());
    let mut user = new_user(&user_id);
    user.put("email", DbValue::from(email.as_str()));
    user.put("emailVerification", DbValue::Bool(false));
    user.put("status", DbValue::Bool(true));
    user.put("password", DbValue::from(hash.as_str()));
    user.put("passwordHistory", documents::strings(&if history > 0 { vec![hash.clone()] } else { Vec::new() }));
    user.put("passwordUpdate", now.clone());
    user.put("hash", DbValue::from(proof.name()));
    user.put("hashOptions", proofs::hash_options(proof.as_ref()));
    user.put("registration", now.clone());
    user.put("reset", DbValue::Bool(false));
    user.put("name", DbValue::from(name.as_str()));
    user.put("mfa", DbValue::Bool(false));
    user.put("prefs", DbValue::Object(Default::default()));
    user.put("sessions", DbValue::Null);
    user.put("tokens", DbValue::Null);
    user.put("memberships", DbValue::Null);
    user.put("authenticators", DbValue::Null);
    user.put("search", DbValue::from([user_id.as_str(), email.as_str(), name.as_str()].join(" ").as_str()));
    user.put("accessedAt", now);
    meta.apply(&mut user);
    user.put("passwordPwned", password_pwned.map(DbValue::Bool).unwrap_or(DbValue::Null));
    let created = store_user(context, user).await?;
    let target = match store_target(context, &created, "email", &email).await? {
        Some(target) => Some(target),
        None => appwrite_core::database::users::target_by_identifier(&db, &email, None).await?,
    };
    db.purge_cached_document("users", created.id()).await?;
    let mut user = User::from(&created);
    user.targets.extend(target);

    context.authorization().remove_role("guests");
    context.authorization().add_role(&user_role(&user.id));
    context.authorization().add_role("users");
    let extension = context.account_model(&user).await?;
    let response = context.created(&AccountModel {
        user: &user,
        render: context.render(),
        impersonator_user_id: None,
        extension: &extension,
    });
    context.events().actor = Some(user.message_payload());
    context.set_user(user);
    Ok(response)
}

/// `(new EmailWhitelist($emails))->isValid($email)`: the address, or its domain as `*@domain`,
/// is listed (case-insensitively, as `WhiteList` compares).
fn whitelisted(list: &[String], email: &str) -> bool {
    let Ok(address) = utopia_emails::Address::new(email) else { return false };
    let lower = |bytes: &[u8]| String::from_utf8_lossy(bytes).to_lowercase();
    let (full, domain) = (lower(address.email().get()), lower(address.email().domain()));
    list.iter().map(|entry| entry.trim()).any(|entry| match entry.contains('*') {
        false => entry.to_lowercase() == full,
        true => entry.starts_with("*@") && entry.matches('*').count() == 1 && entry[2..].to_lowercase() == domain,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whitelist_takes_addresses_and_domains() {
        let list = ["ada@example.com".to_owned(), " *@Corp.io ".to_owned(), "*@*.net".to_owned()];
        assert!(whitelisted(&list, "ada@example.com"));
        assert!(whitelisted(&list, "bob@corp.io"));
        assert!(!whitelisted(&list, "bob@example.com"));
        assert!(!whitelisted(&list, "x@y.net"));
    }
}
