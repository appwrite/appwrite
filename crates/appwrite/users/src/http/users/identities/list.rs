//! `GET /v1/users/identities`: `Modules/Users/Http/Users/Identities/XList.php`.

use utopia_database::PermissionType;
use utopia_database::Query;
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::database::documents::{self, Identity};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::IdentityListModel;

use crate::READ;
use crate::base;

pub const ROUTE: Route = route!(
    GET "/v1/users/identities",
    name: "listIdentities",
    sdk: "listIdentities",
    scopes: READ,
    action: action
);

/// `GET /v1/users/identities`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let mut queries = context.queries(&collections::IDENTITIES)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;
    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }
    let db = context.db()?;
    base::resolve_cursor(&db, "identities", &mut queries, "User").await?;
    let identities = db.find("identities", queries.clone(), PermissionType::Read).await?;
    let total = if include_total { db.count("identities", queries, Some(LIMIT_COUNT)).await? } else { 0 };
    let identities: Vec<Identity> = documents::all(&identities);
    Ok(context.ok(&IdentityListModel { total, identities: &identities, render: context.render() }))
}
