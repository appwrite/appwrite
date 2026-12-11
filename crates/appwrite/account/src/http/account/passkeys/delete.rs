//! `DELETE /v1/account/passkeys/:passkeyId`: `Modules/Account/Http/Account/Passkeys/Delete.php`.

use utopia_http::Response;

use appwrite_core::database::documents::{self, Authenticator};
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::passkeys::{caller_id, caller_sequence, owned};
use crate::{ACCOUNT, GROUPS_RECENT_SESSION, audit};

pub const ROUTE: Route = route!(
    DELETE "/v1/account/passkeys/:passkeyId",
    name: "deletePasskey",
    sdk: "deletePasskey",
    scopes: ACCOUNT,
    audit: audit("passkey.delete", "user/{user.$id}"),
    groups: GROUPS_RECENT_SESSION,
    dry_run: true,
    action: action
);

/// `DELETE /v1/account/passkeys/:passkeyId`: a passkey of the caller's,
/// verified or not. The route needs a recent sign-in (`recentSession`).
pub async fn action(context: &mut Context) -> Result<Response> {
    let passkey_id = context.required_str("passkeyId", &uid())?;
    let (sequence, user_id) = (caller_sequence(context), caller_id(context));
    let db = context.db()?;
    match documents::get::<Authenticator>(&db, "authenticators", &passkey_id).await? {
        Some(passkey) if owned(&passkey, &sequence) => {}
        _ => return Err(Error::new(ErrorType::UserPasskeyNotFound)),
    }
    db.delete_document("authenticators", &passkey_id).await?;
    db.purge_cached_document("users", &user_id).await?;
    Ok(context.no_content())
}
