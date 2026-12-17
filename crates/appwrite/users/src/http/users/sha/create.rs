//! `POST /v1/users/sha`: `Modules/Users/Http/Users/SHA/Create.php`.

use utopia_auth::hashes::Sha;
use utopia_http::Response;

use appwrite_core::params;
use appwrite_core::platform::params::{CustomId, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, Result};

use crate::http::users::creation::{Email, HashKind, ImportedPassword, ShaVersion};
use crate::http::users::import_user;
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", CustomId, "User ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    email: param!("email", Email, "User email."),
    password: param!("password", ImportedPassword(HashKind::Other), "User password hashed using SHA."),
    password_version: param!("passwordVersion", ShaVersion, "Optional SHA version used to hash password. Allowed values are: 'sha1', 'sha224', 'sha256', 'sha384', 'sha512/224', 'sha512/256', 'sha512', 'sha3-224', 'sha3-256', 'sha3-384', 'sha3-512'"),
    name: param!("name", Text(128, ""), "User name. Max length: 128 chars."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/users/sha",
    name: "createSHAUser",
    sdk: "createSHAUser",
    scopes: WRITE,
    summary: "Create user with SHA password",
    description: "Create a new user. Password provided must be hashed with the [SHA](https://en.wikipedia.org/wiki/Secure_Hash_Algorithm) algorithm. Use the [POST /users](https://appwrite.io/docs/server/users#usersCreate) endpoint to create users with a plain text password.",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "user")],
    audit: audit("user.create", "user/{response.$id}"),
    dry_run: true,
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let mut hash = Sha::new();
    if let Some(version) = params.password_version.as_deref().filter(|v| !v.is_empty()) {
        hash.set_version_name(version.as_bytes()).map_err(uncaught)?;
    }
    import_user(context, params.user_id, params.email, params.password, params.name, Box::new(hash)).await
}

/// Setter failures that PHP does not catch surface as 500 errors.
fn uncaught(e: utopia_auth::Error) -> Error {
    Error::internal(e.to_string())
}
