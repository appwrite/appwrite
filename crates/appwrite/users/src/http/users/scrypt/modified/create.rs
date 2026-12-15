//! `POST /v1/users/scrypt-modified`: `Modules/Users/Http/Users/Scrypt/Modified/Create.php`.

use utopia_auth::hashes::ScryptModified;
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::Password;

use crate::http::users::scrypt::argument;
use crate::http::users::{common, finish, name};
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    POST "/v1/users/scrypt-modified",
    name: "createScryptModifiedUser",
    sdk: "createScryptModifiedUser",
    scopes: WRITE,
    audit: audit("user.create", "user/{response.$id}"),
    dry_run: true,
    action: action
);

pub async fn action(context: &mut Context) -> Result<Response> {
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
