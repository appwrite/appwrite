//! `GET /v1/users/:userId/passkeys/:passkeyId`: `Modules/Users/Http/Users/Passkeys/Get.php`.

use super::load_owned;
use crate::READ;
use crate::base;
use appwrite_core::Result;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::PasskeyModel;
use appwrite_core::{ok, params};
use utopia_http::Response;

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    passkey_id: param!("passkeyId", Uid, "Passkey ID."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/passkeys/:passkeyId",
    name: "getUserPasskey",
    sdk: "getPasskey",
    scopes: READ,
    summary: "Get user passkey",
    description: "Get a verified passkey of a user by its unique ID.",
    group: "passkeys",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("passkey")],
    serve: Rust(action)
);

/// `GET /v1/users/:userId/passkeys/:passkeyId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_user(&db, &params.user_id).await?;
    let passkey = load_owned(&db, &user, &params.passkey_id, true).await?;
    Ok(context.ok(&PasskeyModel { passkey: &passkey }))
}
