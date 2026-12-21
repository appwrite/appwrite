//! `PATCH /v1/users/:userId/passkeys/:passkeyId`: `Modules/Users/Http/Users/Passkeys/Update.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::documents::Authenticator;
use appwrite_core::platform::params::{RequiredText, Uid};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::PasskeyModel;
use appwrite_core::{ok, params};

use crate::base;
use crate::http::users::passkeys::load_owned;
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    passkey_id: param!("passkeyId", Uid, "Passkey ID."),
    name: param!("name", RequiredText(128), "Passkey name. Max length: 128 chars."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/passkeys/:passkeyId",
    name: "updateUserPasskey",
    sdk: "updatePasskey",
    scopes: WRITE,
    summary: "Update user passkey",
    description: "Rename a passkey of a user.",
    group: "passkeys",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("passkey")],
    audit: audit("passkey.update", "user/{request.userId}"),
    dry_run: true,
    serve: Rust(action)
);

/// `PATCH /v1/users/:userId/passkeys/:passkeyId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_for_change(&db, &params.user_id, &[]).await?;
    load_owned(&db, &user, &params.passkey_id, true).await?;
    let mut updates = Document::default();
    updates.put("name", Value::from(params.name.as_str()));
    context.commit();
    let updated = db.update_document("authenticators", &params.passkey_id, updates).await?;
    db.purge_cached_document("users", &user.id).await?;
    Ok(context.ok(&PasskeyModel { passkey: &Authenticator::from(&updated) }))
}
