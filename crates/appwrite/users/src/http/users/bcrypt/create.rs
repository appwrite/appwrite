//! `POST /v1/users/bcrypt`: `Modules/Users/Http/Users/Bcrypt/Create.php`.

use utopia_auth::hashes::Bcrypt;
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::params;
use appwrite_core::platform::params::{CustomId, Text};
use appwrite_core::platform::{ActionContext, Route};

use crate::http::users::creation::{Email, HashKind, ImportedPassword};
use crate::http::users::import_user;
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", CustomId, "User ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    email: param!("email", Email, "User email."),
    password: param!("password", ImportedPassword(HashKind::Bcrypt), "User password hashed using Bcrypt."),
    name: param!("name", Text(128, ""), "User name. Max length: 128 chars."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/users/bcrypt",
    name: "createBcryptUser",
    sdk: "createBcryptUser",
    scopes: WRITE,
    summary: "Create user with bcrypt password",
    description: "Create a new user. Password provided must be hashed with the [Bcrypt](https://en.wikipedia.org/wiki/Bcrypt) algorithm. Use the [POST /users](https://appwrite.io/docs/server/users#usersCreate) endpoint to create users with a plain text password.",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "user")],
    audit: audit("user.create", "user/{response.$id}"),
    dry_run: true,
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    import_user(context, params.user_id, params.email, params.password, params.name, Box::new(Bcrypt::new())).await
}
