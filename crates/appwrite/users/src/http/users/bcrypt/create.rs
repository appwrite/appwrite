//! `POST /v1/users/bcrypt`: `Modules/Users/Http/Users/Bcrypt/Create.php`.

use utopia_auth::hashes::Bcrypt;
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::hash;

use crate::http::users::{common, finish, name};
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    POST "/v1/users/bcrypt",
    name: "createBcryptUser",
    sdk: "createBcryptUser",
    scopes: WRITE,
    audit: audit("user.create", "user/{response.$id}"),
    dry_run: true,
    action: action
);

pub async fn action(context: &mut Context) -> Result<Response> {
    let c = common(context, &hash::Bcrypt)?;
    let n = name(context)?;
    finish(context, c, n, Box::new(Bcrypt::new())).await
}
