//! `POST /v1/users/sha`: `Modules/Users/Http/Users/SHA/Create.php`.

use utopia_auth::hashes::Sha;
use utopia_http::Response;
use utopia_validators::object::WhiteList;

use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::Password;
use appwrite_core::{Error, Result};

use crate::http::users::{common, finish, name};
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    POST "/v1/users/sha",
    name: "createSHAUser",
    sdk: "createSHAUser",
    scopes: WRITE,
    audit: audit("user.create", "user/{response.$id}"),
    dry_run: true,
    action: action
);

pub async fn action(context: &mut Context) -> Result<Response> {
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

/// Setter failures that PHP does not catch surface as 500 errors.
fn uncaught(e: utopia_auth::Error) -> Error {
    Error::internal(e.to_string())
}
