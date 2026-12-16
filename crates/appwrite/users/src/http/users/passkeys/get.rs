//! `GET /v1/users/:userId/passkeys/:passkeyId`: `Modules/Users/Http/Users/Passkeys/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::PasskeyModel;
use appwrite_core::validators::uid;

use crate::READ;
use crate::base;
use crate::http::users::passkeys::owned;

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/passkeys/:passkeyId",
    name: "getUserPasskey",
    sdk: "getPasskey",
    scopes: READ,
    action: action
);

/// `GET /v1/users/:userId/passkeys/:passkeyId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let passkey_id = context.required_str("passkeyId", &uid())?;
    let user = base::user_or_404(context, &user_id).await?;
    let passkey = owned(context, &user, &passkey_id, true).await?;
    Ok(context.ok(&PasskeyModel { passkey: &passkey }))
}
