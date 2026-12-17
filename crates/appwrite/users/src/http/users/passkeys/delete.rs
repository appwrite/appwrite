//! `DELETE /v1/users/:userId/passkeys/:passkeyId`: `Modules/Users/Http/Users/Passkeys/Delete.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;

use crate::base;
use crate::http::users::passkeys::owned;
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    DELETE "/v1/users/:userId/passkeys/:passkeyId",
    name: "deleteUserPasskey",
    sdk: "deletePasskey",
    scopes: WRITE,
    audit: audit("passkey.delete", "user/{request.userId}"),
    dry_run: true,
    action: action
);

/// `DELETE /v1/users/:userId/passkeys/:passkeyId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let passkey_id = context.required_str("passkeyId", &uid())?;
    let user = base::user_for_change(context, &user_id, &[]).await?;
    owned(context, &user, &passkey_id, false).await?;
    let db = context.db()?;
    db.delete_document("authenticators", &passkey_id).await?;
    db.purge_cached_document("users", &user.id).await?;
    Ok(context.no_content())
}
