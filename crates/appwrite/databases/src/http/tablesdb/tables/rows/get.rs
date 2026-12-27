//! `GET /v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId`:
//! `Modules/Databases/Http/TablesDB/Tables/Rows/Get.php`, the documents' `Get` under TablesDB's
//! names.

use utopia_http::{Method, Response};

use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};

use crate::http::databases::collections::documents::get::{QUERY_LENGTH, ReadQueries, TransactionId, read};
use crate::{Api, GROUPS, LABELS, ROWS_READ};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID. You can create a new table using the Database service [server integration](https://appwrite.io/docs/references/cloud/server-dart/tablesDB#createTable)."),
    row_id: param!("rowId", ProjectUid, "Row ID."),
    queries: param!("queries", ReadQueries(QUERY_LENGTH), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID to read uncommitted changes within the transaction."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId",
    namespace: "tablesDB",
    name: "getRow",
    sdk: "getRow",
    scopes: ROWS_READ,
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Get row",
    description: "/docs/references/tablesdb/get-row.md",
    group: "rows",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[ok!("row")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        table_id,
        row_id,
        queries,
        // A transaction reads the staged view of the document.
        transaction_id,
    } = params;

    read(context, Api::Tables, database_id, table_id, row_id, queries, transaction_id).await
}
