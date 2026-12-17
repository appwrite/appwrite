//! `POST /v1/users/scrypt`: `Modules/Users/Http/Users/Scrypt/Create.php`.

use utopia_auth::hashes::Scrypt;
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::params;
use appwrite_core::platform::params::{CustomId, RequiredText, Text};
use appwrite_core::platform::{ActionContext, Route};

use crate::http::users::creation::{Email, HashKind, ImportedPassword, ScryptCost};
use crate::http::users::import_user;
use crate::http::users::scrypt::argument;
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", CustomId, "User ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    email: param!("email", Email, "User email."),
    password: param!("password", ImportedPassword(HashKind::Other), "User password hashed using Scrypt."),
    password_salt: param!("passwordSalt", RequiredText(128), "Optional salt used to hash password."),
    password_cpu: param!("passwordCpu", ScryptCost(2, 65536, 8), "Optional CPU cost used to hash password. Must be a power of two, at most 65536."),
    password_memory: param!("passwordMemory", ScryptCost(1, 16, 14), "Optional memory cost used to hash password. Maximum is 16."),
    password_parallel: param!("passwordParallel", ScryptCost(1, 4, 1), "Optional parallelization cost used to hash password. Maximum is 4."),
    password_length: param!("passwordLength", ScryptCost(16, 128, 64), "Optional hash length used to hash password. Must be between 16 and 128."),
    name: param!("name", Text(128, ""), "User name. Max length: 128 chars."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/users/scrypt",
    name: "createScryptUser",
    sdk: "createScryptUser",
    scopes: WRITE,
    summary: "Create user with Scrypt password",
    description: "Create a new user. Password provided must be hashed with the [Scrypt](https://github.com/Tarsnap/scrypt) algorithm. Use the [POST /users](https://appwrite.io/docs/server/users#usersCreate) endpoint to create users with a plain text password.",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "user")],
    audit: audit("user.create", "user/{response.$id}"),
    dry_run: true,
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let mut hash = Scrypt::new();
    hash.set_salt(params.password_salt.as_bytes())
        .and_then(|h| h.set_cpu_cost(params.password_cpu))
        .and_then(|h| h.set_memory_cost(params.password_memory))
        .and_then(|h| h.set_parallel_cost(params.password_parallel))
        .and_then(|h| h.set_length(params.password_length))
        .map_err(argument)?;
    import_user(context, params.user_id, params.email, params.password, params.name, Box::new(hash)).await
}
