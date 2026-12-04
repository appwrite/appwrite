//! `PATCH /v1/users/:userId/passkeys/:passkeyId`: `Modules/Users/Http/Users/Passkeys/Update.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::database::documents::Authenticator;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::PasskeyModel;
use appwrite_core::validators::uid;

use crate::base;
use crate::http::users::passkeys::owned;
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/passkeys/:passkeyId",
    name: "updateUserPasskey",
    sdk: "updatePasskey",
    scopes: WRITE,
    audit: audit("passkey.update", "user/{request.userId}"),
    dry_run: true,
    action: action
);

/// `PATCH /v1/users/:userId/passkeys/:passkeyId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let passkey_id = context.required_str("passkeyId", &uid())?;
    let name = context.required_str("name", &Text::new(128))?;
    let user = base::user_for_change(context, &user_id, &[]).await?;
    owned(context, &user, &passkey_id, true).await?;
    let db = context.db()?;
    let mut updates = Document::default();
    updates.put("name", Value::from(name.as_str()));
    let updated = db.update_document("authenticators", &passkey_id, updates).await?;
    db.purge_cached_document("users", &user.id).await?;
    Ok(context.ok(&PasskeyModel { passkey: &Authenticator::from(&updated) }))
}
