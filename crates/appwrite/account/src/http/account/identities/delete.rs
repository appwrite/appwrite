//! `DELETE /v1/account/identities/:identityId`: `Modules/Account/Http/Account/Identities/Delete.php`.

use utopia_http::Response;

use appwrite_core::database::documents::{self, Identity};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::IdentityModel;
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::{ACCOUNT, audit};

pub const ROUTE: Route = route!(
    DELETE "/v1/account/identities/:identityId",
    name: "deleteIdentity",
    sdk: "deleteIdentity",
    scopes: ACCOUNT,
    event: "users.[userId].identities.[identityId].delete",
    audit: audit("identity.delete", "identity/{request.$identityId}"),
    dry_run: true,
    action: action
);

/// `DELETE /v1/account/identities/:identityId`: an identity the caller may
/// read (its own).
pub async fn action(context: &mut Context) -> Result<Response> {
    let identity_id = context.required_str("identityId", &uid())?;
    let db = context.db()?;
    let Some(identity) = documents::get::<Identity>(&db, "identities", &identity_id).await? else {
        return Err(Error::new(ErrorType::UserIdentityNotFound));
    };
    db.delete_document("identities", &identity_id).await?;
    context.event_param("userId", identity.user_id.clone().unwrap_or_default());
    context.event_param("identityId", identity.id.clone());
    context.event_payload(&IdentityModel { identity: &identity, render: context.render() });
    Ok(context.no_content())
}
