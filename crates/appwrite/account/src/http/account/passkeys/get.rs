//! `GET /v1/account/passkeys/:passkeyId`: `Modules/Account/Http/Account/Passkeys/Get.php`.

use utopia_http::Response;

use appwrite_core::database::documents::{self, Authenticator};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::PasskeyModel;
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::ACCOUNT;
use crate::http::account::passkeys::{caller_sequence, owned};

pub const ROUTE: Route = route!(
    GET "/v1/account/passkeys/:passkeyId",
    name: "getPasskey",
    sdk: "getPasskey",
    scopes: ACCOUNT,
    action: action
);

/// `GET /v1/account/passkeys/:passkeyId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let passkey_id = context.required_str("passkeyId", &uid())?;
    let sequence = caller_sequence(context);
    let db = context.db()?;
    match documents::get::<Authenticator>(&db, "authenticators", &passkey_id).await? {
        Some(passkey) if owned(&passkey, &sequence) && passkey.verified == Some(true) => {
            Ok(context.ok(&PasskeyModel { passkey: &passkey }))
        }
        _ => Err(Error::new(ErrorType::UserPasskeyNotFound)),
    }
}
