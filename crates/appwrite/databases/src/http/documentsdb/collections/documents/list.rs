use appwrite_core::platform::params::{Bool, Uid};
use appwrite_core::platform::{ActionContext, Context, Labels, Route};
use appwrite_core::unported::refuse;
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::databases::collections::documents::get::{ProductTransactionId, QUERY_LENGTH, ReadQueries};
use crate::http::databases::collections::documents::list::{CacheTtl, Page, ProductDatabaseId, list};
use crate::unported::Unported;
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", ProductDatabaseId(Api::Documents), "Database ID."),
    collection_id: param!("collectionId", Uid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    queries: param!("queries", ReadQueries(QUERY_LENGTH), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long."),
    transaction_id: param!("transactionId", ProductTransactionId, "Transaction ID to read uncommitted changes within the transaction."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    ttl: param!("ttl", CacheTtl, "TTL (seconds) for cached responses when caching is enabled for select queries. Must be between 0 and 86400 (24 hours)."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/documentsdb/:databaseId/collections/:collectionId/documents",
    namespace: "documentsDB",
    name: "listDocumentsDBDocuments",
    sdk: "listDocuments",
    scopes: &["documentsdb.documents.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", before_auth: Some(slow_query_log), ..PRODUCT_LABELS },
    summary: "List documents",
    description: "/docs/references/documentsdb/list-documents.md",
    group: "documents",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "documentList")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, queries, transaction_id, total, ttl } = params;

    let page = Page { queries, transaction_id, total, ttl };

    list(context, Api::Documents, database_id, collection_id, page).await
}

/// Cloud's PHP serves this list with its own class, which also logs slow queries.
fn slow_query_log(context: &mut Context) -> Result<()> {
    if context.state.config.edition == "cloud" {
        return Err(refuse(context, Unported::SlowQueryLog));
    }
    Ok(())
}
