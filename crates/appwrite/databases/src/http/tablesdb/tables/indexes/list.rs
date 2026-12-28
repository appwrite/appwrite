//! `GET /v1/tablesdb/:databaseId/tables/:tableId/indexes`.

use appwrite_core::platform::params::{Bool, ProjectUid};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::http::schema::{CatalogQueries, Resource};
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID. You can create a new table using the Database service [server integration](https://appwrite.io/docs/references/cloud/server-dart/tablesDB#createTable)."),
    queries: param!("queries", CatalogQueries(Resource::Index, Api::Tables), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following columns: key, type, status, attributes, error"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/tablesdb/:databaseId/tables/:tableId/indexes",
    namespace: "tablesDB",
    name: "listColumnIndexes",
    sdk: "listIndexes",
    scopes: &["tables.read", "collections.read", "indexes.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "List indexes",
    description: "/docs/references/tablesdb/list-indexes.md",
    group: "indexes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[ok!("columnIndexList")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        table_id,
        queries,
        // A disabled total skips the catalog count.
        total,
    } = params;

    queries.list(context, Some(&database_id), Some(&table_id), total).await
}
