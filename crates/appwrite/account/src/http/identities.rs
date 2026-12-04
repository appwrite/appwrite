//! The OAuth identities of the account.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;

use appwrite_core::database::cursor::resolve_cursor;
use appwrite_core::database::documents::{self, Identity};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::Context;
use appwrite_core::response::{IdentityListModel, IdentityModel};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

/// `GET /v1/account/identities`.
pub async fn list(context: &mut Context) -> Result<Response> {
    let mut queries = context.queries(&collections::IDENTITIES)?;
    let include_total = context.optional_bool("total", true)?;
    let sequence = context.roles_user().map(|user| user.sequence).unwrap_or_default();
    queries.push(Query::equal("userInternalId", [sequence.to_string()]));

    let db = context.db()?;
    resolve_cursor(&db, "identities", &mut queries, "Identity").await?;
    let filters = Query::group_by_type(&queries)?.filters;
    let identities = db.find("identities", queries, PermissionType::Read).await?;
    let total = if include_total { db.count("identities", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    let identities: Vec<Identity> = documents::all(&identities);
    Ok(context.ok(&IdentityListModel { total, identities: &identities, render: context.render() }))
}

/// `DELETE /v1/account/identities/:identityId`: an identity the caller may
/// read (its own).
pub async fn delete(context: &mut Context) -> Result<Response> {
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
