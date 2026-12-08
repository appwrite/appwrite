//! `GET /v1/storage/buckets`: `Modules/Storage/Http/Buckets/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::database::cursor::resolve_cursor;
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};

use crate::{BUCKETS_READ, model};

pub const ROUTE: Route = route!(
    GET "/v1/storage/buckets",
    name: "listBuckets",
    scopes: BUCKETS_READ,
    usage: "",
    action: action
);

/// `GET /v1/storage/buckets`: the buckets the caller may read, each with a
/// `totalSize` of `0`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let mut queries = context.queries(&collections::BUCKETS)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;

    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }
    let db = context.db()?;
    resolve_cursor(&db, "buckets", &mut queries, "Bucket").await?;
    let filters = Query::group_by_type(&queries)?.filters;
    let buckets = db.find("buckets", queries, PermissionType::Read).await?;
    let total = if include_total { db.count("buckets", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    let items = buckets.iter().map(model::bucket).collect();
    Ok(model::respond(model::list(total, "buckets", items)))
}
