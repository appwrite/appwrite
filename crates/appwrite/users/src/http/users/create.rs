//! `POST /v1/users`: `Modules/Users/Http/Users/Create.php`.

use serde_json::Value;
use utopia_auth::hashes::Plaintext;
use utopia_http::Response;

use appwrite_core::params;
use appwrite_core::platform::params::{CustomId, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::UserModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::base::{self, NewUser};
use crate::http::users::creation::{Contact, ContactKind, NewPassword};
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", CustomId, "User ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    email: param!("email", Contact(ContactKind::Email), "User email."),
    phone: param!("phone", Contact(ContactKind::Phone), "Phone number. Format this number with a leading '+' and a country code, e.g., +16175551212."),
    password: param!("password", NewPassword, "Plain text user password. Must be at least 8 chars."),
    name: param!("name", Text(128, ""), "User name. Max length: 128 chars."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/users",
    name: "createUser",
    sdk: "create",
    scopes: WRITE,
    summary: "Create user",
    description: "Create a new user.",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "user")],
    audit: audit("user.create", "user/{response.$id}"),
    dry_run: true,
    serve: Rust(action)
);

/// `POST /v1/users`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { user_id, email, phone, password, name } = params;
    let policy = context.project().auth("passwordPwned").cloned().unwrap_or(Value::Null);
    let enabled = policy.get("enabled").map(php_std::value::truthy).unwrap_or(true);
    let password_pwned = match password.as_deref() {
        Some(p) if !p.is_empty() && enabled => Some(context.is_pwned(p).await?),
        _ => None,
    };
    if password_pwned == Some(true) && policy.get("users").map(php_std::value::truthy).unwrap_or(false) {
        return Err(Error::new(ErrorType::UserPasswordPwned));
    }

    let user = base::create_user(
        context,
        NewUser { hash: Box::new(Plaintext::new()), user_id, email, password, phone, name: Some(name), password_pwned },
    )
    .await?;
    Ok(context.created(&UserModel { user: &user, render: context.render() }))
}
