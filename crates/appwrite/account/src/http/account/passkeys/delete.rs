//! `DELETE /v1/account/passkeys/:passkeyId`: `Modules/Account/Http/Account/Passkeys/Delete.php`.

use utopia_http::Response;

use appwrite_core::database::documents::{self, Authenticator};
use appwrite_core::params;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::passkeys::{caller_id, caller_sequence, owned};
use crate::{ACCOUNT, GROUPS_RECENT_SESSION, audit};

params! { Params {
    passkey_id: param!("passkeyId", Uid, "Passkey ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/account/passkeys/:passkeyId",
    name: "deletePasskey",
    sdk: "deletePasskey",
    scopes: ACCOUNT,
    audit: audit("passkey.delete", "user/{user.$id}"),
    groups: GROUPS_RECENT_SESSION,
    dry_run: true,
    summary: "Delete passkey",
    description: "Delete a passkey from the currently logged in user. The passkey can no longer be used to sign in, although it may remain stored on the user's device. The session must have signed in or completed an MFA challenge within the last 10 minutes.",
    group: "passkeys",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(204, "none")],
    serve: Rust(action)
);

/// `DELETE /v1/account/passkeys/:passkeyId`: a passkey of the caller's,
/// verified or not. The route needs a recent sign-in (`recentSession`).
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let passkey_id = params.passkey_id;
    let (sequence, user_id) = (caller_sequence(context), caller_id(context));
    let db = context.db()?;
    match documents::get::<Authenticator>(&db, "authenticators", &passkey_id).await? {
        Some(passkey) if owned(&passkey, &sequence) => {}
        _ => return Err(Error::new(ErrorType::UserPasskeyNotFound)),
    }
    context.commit();
    db.delete_document("authenticators", &passkey_id).await?;
    db.purge_cached_document("users", &user_id).await?;
    Ok(context.no_content())
}
