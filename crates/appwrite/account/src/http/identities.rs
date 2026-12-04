//! The OAuth identities of the account.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::cursor::resolve_cursor;
use appwrite_core::database::documents::{self, Identity};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::Context;
use appwrite_core::response::IdentityListModel;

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
