//! `GET /v1/account/passkeys/:passkeyId`: `Modules/Account/Http/Account/Passkeys/Get.php`.

use utopia_http::Response;

use appwrite_core::database::documents::{self, Authenticator, User};
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::PasskeyModel;
use appwrite_core::{Error, ErrorType, Result};
use appwrite_core::{ok, params};

use crate::ACCOUNT;

params! { Params {
    passkey_id: param!("passkeyId", Uid, "Passkey ID."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/account/passkeys/:passkeyId",
    name: "getPasskey",
    sdk: "getPasskey",
    scopes: ACCOUNT,
    summary: "Get passkey",
    description: "Get a verified passkey of the currently logged in user by its unique ID.",
    group: "passkeys",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[ok!("passkey")],
    serve: Rust(action)
);

/// `GET /v1/account/passkeys/:passkeyId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let fallback = User::default();
    let user = context.user().unwrap_or(&fallback);
    let passkey = documents::get::<Authenticator>(&db, "authenticators", &params.passkey_id)
        .await?
        .filter(|passkey| passkey.is_passkey_of(user) && passkey.verified == Some(true))
        .ok_or_else(|| Error::new(ErrorType::UserPasskeyNotFound))?;
    Ok(context.ok(&PasskeyModel { passkey: &passkey }))
}
