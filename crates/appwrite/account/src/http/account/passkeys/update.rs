//! `PATCH /v1/account/passkeys/:passkeyId`: `Modules/Account/Http/Account/Passkeys/Update.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::database::documents::{self, Authenticator};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::PasskeyModel;
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::passkeys::{caller_id, caller_sequence, owned};
use crate::{ACCOUNT, audit};

pub const ROUTE: Route = route!(
    PATCH "/v1/account/passkeys/:passkeyId",
    name: "updatePasskey",
    sdk: "updatePasskey",
    scopes: ACCOUNT,
    audit: audit("passkey.update", "user/{user.$id}"),
    dry_run: true,
    action: action
);

/// `PATCH /v1/account/passkeys/:passkeyId`: renames a verified passkey.
pub async fn action(context: &mut Context) -> Result<Response> {
    let passkey_id = context.required_str("passkeyId", &uid())?;
    let name = context.required_str("name", &Text::new(128))?;
    let (sequence, user_id) = (caller_sequence(context), caller_id(context));
    let db = context.db()?;
    match documents::get::<Authenticator>(&db, "authenticators", &passkey_id).await? {
        Some(passkey) if owned(&passkey, &sequence) && passkey.verified == Some(true) => {}
        _ => return Err(Error::new(ErrorType::UserPasskeyNotFound)),
    }
    let mut updates = Document::default();
    updates.put("name", Value::from(name.as_str()));
    let updated = db.update_document("authenticators", &passkey_id, updates).await?;
    db.purge_cached_document("users", &user_id).await?;
    Ok(context.ok(&PasskeyModel { passkey: &Authenticator::from(&updated) }))
}
