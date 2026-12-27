//! `POST /v1/databases/:databaseId/collections/:collectionId/documents/query` (Queries/Create.php).

use crate::http::databases::collections::documents::get::{ReadQueries, TransactionId};
use crate::http::databases::collections::documents::list::{CacheTtl, ListDatabaseId, Page, list};
use crate::write::WRITE_LIMITS;
use crate::{Api, DOCUMENTS_READ, GROUPS, LABELS};
use appwrite_core::platform::params::{Bool, ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method as HttpMethod, Response};

params! { Params {
    database_id: param!("databaseId", ListDatabaseId(Api::Collections), "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    queries: param!("queries", ReadQueries(0), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID to read uncommitted changes within the transaction."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    ttl: param!("ttl", CacheTtl, "TTL (seconds) for caching list responses. Responses are stored in an in-memory key-value cache, keyed per project, collection, schema version (attributes and indexes), caller authorization roles, and the exact query — so users with different permissions never share cached entries. Schema changes invalidate cached entries automatically; document writes do not, so choose a TTL you are comfortable serving as stale data. Set to 0 to disable caching. Lists with join queries are not cached. Must be between 0 and 86400 (24 hours)."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    HttpMethod::POST, "/v1/databases/:databaseId/collections/:collectionId/documents/query",
    namespace: "databases",
    name: "createDocumentsQuery",
    sdk: "createQuery",
    scopes: DOCUMENTS_READ,
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}/documents", abuse: WRITE_LIMITS, ..LABELS },
    summary: "Create query",
    description: "/docs/references/databases/create-query.md",
    group: "documents",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[ok!("documentList")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.createQuery" },
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        collection_id,
        queries,
        transaction_id,
        total,
        // A zero TTL bypasses the list cache.
        ttl,
    } = params;

    let page = Page { queries, transaction_id, total, ttl };

    list(context, Api::Collections, database_id, collection_id, page).await
}
