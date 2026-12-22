//! `DELETE /v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId`:
//! `Modules/Databases/Http/TablesDB/Tables/Rows/Delete.php`, the documents' `Delete` under TablesDB's
//! names.

use utopia_http::{Method, Response};

use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};

use crate::http::databases::collections::documents::delete::delete;
use crate::write::DELETE_LIMITS;
use crate::{Api, GROUPS, LABELS, ROWS_WRITE};

use crate::http::databases::collections::documents::get::TransactionId;
use crate::write::WriteDatabaseId;
use appwrite_core::params;
use appwrite_core::platform::params::ProjectUid;

params! { Params {
    database_id: param!("databaseId", WriteDatabaseId, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID. You can create a new table using the Database service [server integration](https://appwrite.io/docs/references/cloud/server-dart/tablesDB#createTable)."),
    row_id: param!("rowId", ProjectUid, "Row ID."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId",
    namespace: "tablesDB",
    name: "deleteRow",
    sdk: "deleteRow",
    scopes: ROWS_WRITE,
    event: Some("databases.[databaseId].tables.[tableId].rows.[rowId].delete"),
    audit: Some(Audit { event: "row.delete", resource: "database/{request.databaseId}/table/{request.tableId}/row/{request.rowId}" }),
    groups: GROUPS,
    labels: Labels {
        usage_resource: "database/{request.databaseId}/table/{request.tableId}/row/{request.rowId}",
        abuse: DELETE_LIMITS,
        dry_run: true,
        before_auth: Some(crate::write::before_auth),
        before_abuse: Some(|context| Box::pin(crate::write::check_relationships(context, Api::Tables))),
        ..LABELS
    },
    summary: "Delete row",
    description: "/docs/references/tablesdb/delete-row.md",
    group: "rows",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        table_id,
        row_id,
        // A staged delete publishes its event at commit.
        transaction_id,
    } = params;

    delete(context, Api::Tables, database_id, table_id, row_id, transaction_id).await
}
