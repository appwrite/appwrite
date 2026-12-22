//! `GET /v1/storage/buckets`: `Modules/Storage/Http/Buckets/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::database::cursor::resolve_cursor;
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::params;
use appwrite_core::platform::{Context, Route};

use crate::schema::{self, bucket as bucket_attr};
use crate::{BUCKETS_READ, model};

appwrite_core::params! { spec Params {
    appwrite_core::param!("queries", params::StaticQueries("Buckets"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: enabled, name, fileSecurity, maximumFileSize, encryption, antivirus, transformations, stripMetadata"),
    appwrite_core::param!("search", params::Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    appwrite_core::param!("total", params::Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

const SDK: params::Contract = crate::contract::buckets(
    "List buckets",
    "Get a list of all the storage buckets. You can use the query params to filter your results.",
    Params::FIELDS,
    &[(200, "bucketList")],
);

pub const ROUTE: Route = route!(
    GET "/v1/storage/buckets",
    name: "listBuckets",
    scopes: BUCKETS_READ,
    usage: "",
    contract: SDK,
    action: action
);

/// `GET /v1/storage/buckets`: the buckets the caller may read, each with a
/// `totalSize` of `0`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let mut queries = context.queries(&collections::BUCKETS)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;

    if !search.is_empty() {
        queries.push(Query::search(bucket_attr::SEARCH, &search));
    }
    let db = context.db()?;
    resolve_cursor(&db, schema::BUCKETS, &mut queries, "Bucket").await?;
    let filters = Query::group_by_type(&queries)?.filters;
    let buckets = db.find(schema::BUCKETS, queries, PermissionType::Read).await?;
    let total = if include_total { db.count(schema::BUCKETS, filters, Some(LIMIT_COUNT)).await? } else { 0 };
    let items = buckets.iter().map(model::bucket).collect();
    Ok(model::respond(model::list(total, schema::BUCKETS, items)))
}
