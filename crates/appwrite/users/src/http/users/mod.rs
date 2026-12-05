pub mod argon2;
pub mod bcrypt;
pub mod create;
pub mod delete;
pub mod email;
pub mod get;
pub mod identities;
pub mod impersonator;
pub mod jwts;
pub mod labels;
pub mod list;
pub mod md5;
pub mod memberships;
pub mod mfa;
pub mod name;
pub mod passkeys;
pub mod password;
pub mod phone;
pub mod phpass;
pub mod prefs;
pub mod scrypt;
pub mod sessions;
pub mod sha;
pub mod status;
pub mod targets;
pub mod tokens;
pub mod verification;

use utopia_auth::Hash;
use utopia_database::{Document, Value as DbValue};
use utopia_http::Response;
use utopia_validators::object::{Text, Validator};

use appwrite_core::Result;
use appwrite_core::database::documents::User;
use appwrite_core::platform::Context;
use appwrite_core::response::UserModel;
use appwrite_core::validators::CustomId;
use utopia_emails::EmailValidator;

use crate::base::{self, NewUser};

pub(super) async fn respond(context: &mut Context, user: &User) -> Result<Response> {
    context.event_param("userId", user.id.clone());
    Ok(context.ok(&UserModel { user, render: context.render() }))
}

/// `getDocument('users', $userId)` then `updateDocument` with one attribute.
pub(super) async fn update_one(context: &mut Context, user_id: &str, key: &str, value: DbValue) -> Result<Response> {
    let user = base::user_for_change(context, user_id, &[]).await?;
    let mut updates = Document::default();
    updates.put(key, value);
    let user = base::update_user(context, &user.id, updates, &[base::TARGETS]).await?;
    respond(context, &user).await
}

pub(super) struct Common {
    user_id: String,
    email: String,
    password: String,
}

pub(super) fn common(context: &Context, password: &dyn Validator) -> Result<Common> {
    Ok(Common {
        user_id: context.required_str("userId", &CustomId)?,
        email: context.required_str("email", &EmailValidator::default())?,
        password: context.required_str("password", password)?,
    })
}

pub(super) fn name(context: &Context) -> Result<Option<String>> {
    context.optional_str("name", "", &Text::new(128))
}

pub(super) async fn finish(
    context: &mut Context,
    c: Common,
    name: Option<String>,
    hash: Box<dyn Hash>,
) -> Result<Response> {
    let user = base::create_user(
        context,
        NewUser {
            hash,
            user_id: c.user_id,
            email: Some(c.email),
            password: Some(c.password),
            phone: None,
            name,
            password_pwned: None,
        },
    )
    .await?;
    Ok(context.created(&UserModel { user: &user, render: context.render() }))
}
