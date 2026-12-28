//! `POST /v1/tablesdb/:databaseId/tables/:tableId/rows/query` (Queries/Create.php).

use crate::http::databases::collections::documents::get::{ReadQueries, TransactionId};
use crate::http::databases::collections::documents::list::{CacheTtl, ListDatabaseId, Page, list};
use crate::write::WRITE_LIMITS;
use crate::{Api, GROUPS, LABELS, ROWS_READ};
use appwrite_core::platform::params::{Bool, ProjectUid};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method as HttpMethod, Response};

params! { Params {
    database_id: param!("databaseId", ListDatabaseId(Api::Tables), "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID. You can create a new table using the TablesDB service [server integration](https://appwrite.io/docs/products/databases/tables#create-table)."),
    queries: param!("queries", ReadQueries(0), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID to read uncommitted changes within the transaction."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    ttl: param!("ttl", CacheTtl, "TTL (seconds) for caching list responses. Responses are stored in an in-memory key-value cache, keyed per project, table, schema version (columns and indexes), caller authorization roles, and the exact query — so users with different permissions never share cached entries. Schema changes invalidate cached entries automatically; row writes do not, so choose a TTL you are comfortable serving as stale data. Set to 0 to disable caching. Lists with join queries are not cached. Must be between 0 and 86400 (24 hours)."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    HttpMethod::POST, "/v1/tablesdb/:databaseId/tables/:tableId/rows/query",
    namespace: "tablesDB",
    name: "createRowsQuery",
    sdk: "createQuery",
    scopes: ROWS_READ,
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", abuse: WRITE_LIMITS, ..LABELS },
    summary: "Create query",
    description: "/docs/references/tablesdb/create-query.md",
    group: "rows",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[ok!("rowList")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        table_id,
        queries,
        transaction_id,
        total,
        // A zero TTL bypasses the list cache.
        ttl,
    } = params;

    let page = Page { queries, transaction_id, total, ttl };

    list(context, Api::Tables, database_id, table_id, page).await
}
