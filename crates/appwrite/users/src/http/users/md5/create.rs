//! `POST /v1/users/md5`: `Modules/Users/Http/Users/MD5/Create.php`.

use utopia_auth::hashes::Md5;
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::Password;

use crate::http::users::{common, finish, name};
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    POST "/v1/users/md5",
    name: "createMD5User",
    sdk: "createMD5User",
    scopes: WRITE,
    audit: audit("user.create", "user/{response.$id}"),
    dry_run: true,
    action: action
);

pub async fn action(context: &mut Context) -> Result<Response> {
    let c = common(context, &Password::default())?;
    let n = name(context)?;
    finish(context, c, n, Box::new(Md5::new())).await
}
