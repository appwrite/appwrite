//! `POST /v1/users`: `Modules/Users/Http/Users/Create.php`.

use serde_json::{Value, json};
use utopia_auth::hashes::Plaintext;
use utopia_http::Response;
use utopia_validators::object::{AllOf, Nullable, Text, Validator};

use appwrite_core::platform::{Context, Route};
use appwrite_core::response::UserModel;
use appwrite_core::validators::{CustomId, PasswordDictionary, PasswordStrength, Phone};
use appwrite_core::{Error, ErrorType, Result};
use utopia_emails::EmailValidator;

use crate::base::{self, NewUser};
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    POST "/v1/users",
    name: "createUser",
    sdk: "create",
    scopes: WRITE,
    audit: audit("user.create", "user/{response.$id}"),
    dry_run: true,
    action: action
);

/// `POST /v1/users`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &CustomId)?;
    let email = context.optional("email", Value::Null, &Nullable(EmailValidator::default()))?;
    let phone = context.optional("phone", Value::Null, &Nullable(Phone::default()))?;
    let state = context.state.clone();
    let password_validator = Nullable(AllOf::new(vec![
        Box::new(PasswordStrength::from_policy(context.project.auth("passwordStrength"), false))
            as Box<dyn Validator + '_>,
        Box::new(PasswordDictionary {
            dictionary: &state.dictionary,
            enabled: context.project.auth_bool("passwordDictionary", false),
            allow_empty: false,
            deny_list: context.project.auth_strings("passwordDictionaryDenyList"),
        }),
    ]));
    let password = context.optional("password", json!(""), &password_validator)?;
    let name = context.optional_str("name", "", &Text::new(128))?;

    let email = email.as_str().map(str::to_owned);
    let phone = phone.as_str().map(str::to_owned);
    let password = password.as_str().map(str::to_owned);

    let policy = context.project.auth("passwordPwned").cloned().unwrap_or(Value::Null);
    let enabled = policy.get("enabled").map(php_std::value::truthy).unwrap_or(true);
    let password_pwned = match password.as_deref() {
        Some(p) if !p.is_empty() && enabled => Some(context.state.pwned.is_pwned(p).await?),
        _ => None,
    };
    if password_pwned == Some(true) && policy.get("users").map(php_std::value::truthy).unwrap_or(false) {
        return Err(Error::new(ErrorType::UserPasswordPwned));
    }

    let user = base::create_user(
        context,
        NewUser { hash: Box::new(Plaintext::new()), user_id, email, password, phone, name, password_pwned },
    )
    .await?;
    Ok(context.created(&UserModel { user: &user, render: context.render() }))
}
