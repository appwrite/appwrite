//! Import users with pre-hashed passwords (`POST /v1/users/<algorithm>`).

use utopia_auth::Hash;
use utopia_auth::hashes::{Argon2, Bcrypt, Md5, PHPass, Scrypt, ScryptModified, Sha};
use utopia_http::Response;
use utopia_validators::object::{Range, Text, Validator, WhiteList};

use appwrite_core::platform::Context;
use appwrite_core::response::UserModel;
use appwrite_core::validators::{CustomId, Password, hash};
use appwrite_core::{Error, ErrorType, Result};
use utopia_emails::EmailValidator;

use crate::base::{self, NewUser};

struct Common {
    user_id: String,
    email: String,
    password: String,
}

fn common(context: &Context, password: &dyn Validator) -> Result<Common> {
    Ok(Common {
        user_id: context.required_str("userId", &CustomId)?,
        email: context.required_str("email", &EmailValidator::default())?,
        password: context.required_str("password", password)?,
    })
}

fn name(context: &Context) -> Result<Option<String>> {
    context.optional_str("name", "", &Text::new(128))
}

async fn finish(context: &mut Context, c: Common, name: Option<String>, hash: Box<dyn Hash>) -> Result<Response> {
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

/// Setter failures that PHP does not catch surface as 500 errors.
fn uncaught(e: utopia_auth::Error) -> Error {
    Error::internal(e.to_string())
}

/// Setter failures PHP catches as `InvalidArgumentException` are invalid
/// arguments; anything else stays a 500.
fn argument(e: utopia_auth::Error) -> Error {
    match e {
        utopia_auth::Error::InvalidArgument(m) => Error::with_message(ErrorType::GeneralArgumentInvalid, m),
        other => Error::internal(other.to_string()),
    }
}

pub async fn argon2(context: &mut Context) -> Result<Response> {
    let c = common(context, &hash::Argon2)?;
    let n = name(context)?;
    finish(context, c, n, Box::new(Argon2::new())).await
}

pub async fn bcrypt(context: &mut Context) -> Result<Response> {
    let c = common(context, &hash::Bcrypt)?;
    let n = name(context)?;
    finish(context, c, n, Box::new(Bcrypt::new())).await
}

pub async fn md5(context: &mut Context) -> Result<Response> {
    let c = common(context, &Password::default())?;
    let n = name(context)?;
    finish(context, c, n, Box::new(Md5::new())).await
}

pub async fn sha(context: &mut Context) -> Result<Response> {
    let c = common(context, &Password::default())?;
    let version = context.optional_str(
        "passwordVersion",
        "",
        &WhiteList::new(&[
            "sha1",
            "sha224",
            "sha256",
            "sha384",
            "sha512/224",
            "sha512/256",
            "sha512",
            "sha3-224",
            "sha3-256",
            "sha3-384",
            "sha3-512",
        ]),
    )?;
    let n = name(context)?;
    let mut hash = Sha::new();
    if let Some(version) = version.as_deref().filter(|v| !v.is_empty()) {
        hash.set_version_name(version.as_bytes()).map_err(uncaught)?;
    }
    finish(context, c, n, Box::new(hash)).await
}

pub async fn phpass(context: &mut Context) -> Result<Response> {
    let c = common(context, &hash::PHPass)?;
    let n = name(context)?;
    finish(context, c, n, Box::new(PHPass::new())).await
}

pub async fn scrypt(context: &mut Context) -> Result<Response> {
    let c = common(context, &Password::default())?;
    let salt = context.required_str("passwordSalt", &Text::new(128))?;
    let cpu = context.required("passwordCpu", &Range::new(2, 65536))?;
    let memory = context.required("passwordMemory", &Range::new(1, 16))?;
    let parallel = context.required("passwordParallel", &Range::new(1, 4))?;
    let length = context.required("passwordLength", &Range::new(16, 128))?;
    let n = name(context)?;
    let as_int = |v: &serde_json::Value| Range::value(v).unwrap_or(0);
    let mut hash = Scrypt::new();
    hash.set_salt(salt.as_bytes())
        .and_then(|h| h.set_cpu_cost(as_int(&cpu)))
        .and_then(|h| h.set_memory_cost(as_int(&memory)))
        .and_then(|h| h.set_parallel_cost(as_int(&parallel)))
        .and_then(|h| h.set_length(as_int(&length)))
        .map_err(argument)?;
    finish(context, c, n, Box::new(hash)).await
}

pub async fn scrypt_modified(context: &mut Context) -> Result<Response> {
    let c = common(context, &Password::default())?;
    let salt = context.required_str("passwordSalt", &Text::new(128))?;
    let separator = context.required_str("passwordSaltSeparator", &Text::new(128))?;
    let signer = context.required_str("passwordSignerKey", &Text::new(128))?;
    let n = name(context)?;
    let mut hash = ScryptModified::new();
    hash.set_salt(salt.as_bytes())
        .and_then(|h| h.set_salt_separator(separator.as_bytes()))
        .and_then(|h| h.set_signer_key(signer.as_bytes()))
        .map_err(argument)?;
    finish(context, c, n, Box::new(hash)).await
}
