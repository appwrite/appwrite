//! `POST /v1/users/argon2`: `Modules/Users/Http/Users/Argon2/Create.php`.

use utopia_auth::hashes::Argon2;
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::hash;

use crate::http::users::{common, finish, name};
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    POST "/v1/users/argon2",
    name: "createArgon2User",
    sdk: "createArgon2User",
    scopes: WRITE,
    audit: audit("user.create", "user/{response.$id}"),
    dry_run: true,
    action: action
);

pub async fn action(context: &mut Context) -> Result<Response> {
    let c = common(context, &hash::Argon2)?;
    let n = name(context)?;
    finish(context, c, n, Box::new(Argon2::new())).await
}
