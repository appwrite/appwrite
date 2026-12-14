//! `GET /v1/messaging/providers`: `Modules/Messaging/Http/Providers/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::database::cursor::resolve_cursor_skipping_authorization;
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};

use crate::PROVIDERS_READ;
use crate::model::{self, PROVIDER};

pub const ROUTE: Route = route!(
    GET "/v1/messaging/providers",
    name: "listProviders",
    scopes: PROVIDERS_READ,
    resource: "providers",
    action: action
);

/// `GET /v1/messaging/providers`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let mut queries = context.queries(&collections::PROVIDERS)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;

    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }
    let db = context.db()?;
    resolve_cursor_skipping_authorization(&db, "providers", &mut queries, "Provider").await?;
    let filters = Query::group_by_type(&queries)?.filters;
    let providers = db.find("providers", queries, PermissionType::Read).await?;
    let total = if include_total { db.count("providers", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    model::list(&PROVIDER, total, &providers)
}
