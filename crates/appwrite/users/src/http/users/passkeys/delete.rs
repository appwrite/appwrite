//! `DELETE /v1/users/:userId/passkeys/:passkeyId`: `Modules/Users/Http/Users/Passkeys/Delete.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::params;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};

use crate::base;
use crate::http::users::passkeys::load_owned;
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    passkey_id: param!("passkeyId", Uid, "Passkey ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/users/:userId/passkeys/:passkeyId",
    name: "deleteUserPasskey",
    sdk: "deletePasskey",
    scopes: WRITE,
    summary: "Delete user passkey",
    description: "Delete a passkey from a user, for example when a device is lost. The passkey can no longer be used to sign in.",
    group: "passkeys",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    audit: audit("passkey.delete", "user/{request.userId}"),
    dry_run: true,
    serve: Rust(action)
);

/// `DELETE /v1/users/:userId/passkeys/:passkeyId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_for_change(&db, &params.user_id, &[]).await?;
    load_owned(&db, &user, &params.passkey_id, false).await?;
    context.commit();
    db.delete_document("authenticators", &params.passkey_id).await?;
    db.purge_cached_document("users", &user.id).await?;
    Ok(context.no_content())
}
