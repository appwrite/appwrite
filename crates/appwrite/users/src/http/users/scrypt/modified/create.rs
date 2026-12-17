//! `POST /v1/users/scrypt-modified`: `Modules/Users/Http/Users/Scrypt/Modified/Create.php`.

use utopia_auth::hashes::ScryptModified;
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::params;
use appwrite_core::platform::params::{CustomId, RequiredText, Text};
use appwrite_core::platform::{ActionContext, Route};

use crate::http::users::creation::{Email, HashKind, ImportedPassword};
use crate::http::users::import_user;
use crate::http::users::scrypt::argument;
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", CustomId, "User ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    email: param!("email", Email, "User email."),
    password: param!("password", ImportedPassword(HashKind::Other), "User password hashed using Scrypt Modified."),
    password_salt: param!("passwordSalt", RequiredText(128), "Salt used to hash password."),
    password_salt_separator: param!("passwordSaltSeparator", RequiredText(128), "Salt separator used to hash password."),
    password_signer_key: param!("passwordSignerKey", RequiredText(128), "Signer key used to hash password."),
    name: param!("name", Text(128, ""), "User name. Max length: 128 chars."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/users/scrypt-modified",
    name: "createScryptModifiedUser",
    sdk: "createScryptModifiedUser",
    scopes: WRITE,
    summary: "Create user with Scrypt modified password",
    description: "Create a new user. Password provided must be hashed with the [Scrypt Modified](https://gist.github.com/Meldiron/eecf84a0225eccb5a378d45bb27462cc) algorithm. Use the [POST /users](https://appwrite.io/docs/server/users#usersCreate) endpoint to create users with a plain text password.",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "user")],
    audit: audit("user.create", "user/{response.$id}"),
    dry_run: true,
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let mut hash = ScryptModified::new();
    hash.set_salt(params.password_salt.as_bytes())
        .and_then(|h| h.set_salt_separator(params.password_salt_separator.as_bytes()))
        .and_then(|h| h.set_signer_key(params.password_signer_key.as_bytes()))
        .map_err(argument)?;
    import_user(context, params.user_id, params.email, params.password, params.name, Box::new(hash)).await
}
