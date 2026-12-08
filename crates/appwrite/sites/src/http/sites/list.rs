//! `GET /v1/sites`: `Modules/Sites/Http/Sites/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::database::cursor::resolve_cursor;
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_functions::model::{self, SITE};

use crate::READ;

pub const ROUTE: Route = route!(
    GET "/v1/sites",
    name: "listSites",
    sdk: "list",
    scopes: READ,
    usage: "",
    action: action
);

/// `GET /v1/sites`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let mut queries = context.queries(&collections::SITES)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;

    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }
    let db = context.db()?;
    resolve_cursor(&db, "sites", &mut queries, "Site").await?;
    let filters = Query::group_by_type(&queries)?.filters;
    let sites = db.find("sites", queries, PermissionType::Read).await?;
    let total = if include_total { db.count("sites", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    model::list(context, &SITE, total, &sites, context.state.hooks.site_attributes(context), &[])
}
