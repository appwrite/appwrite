//! `PATCH /v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId/:column/decrement`.

use utopia_http::{Method, Response};

use crate::http::databases::collections::documents::get::TransactionId;
use crate::http::databases::collections::documents::numeric::{self, Bound, Change, Delta, Mutation, ProjectKey};
use crate::write::{WRITE_LIMITS, WriteDatabaseId};
use crate::{Api, GROUPS, LABELS, ROWS_WRITE};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, ok, params};

params! { Params {
    database_id: param!("databaseId", WriteDatabaseId, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID."),
    row_id: param!("rowId", ProjectUid, "Row ID."),
    column: param!("column", ProjectKey, "Column key."),
    value: param!("value", Delta, "Value to increment the column by. The value must be a number."),
    min: param!("min", Bound("0"), "Minimum value for the column. If the current value is lesser than this value, an exception will be thrown."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId/:column/decrement",
    namespace: "tablesDB",
    name: "decrementRowColumn",
    sdk: "decrementRowColumn",
    scopes: ROWS_WRITE,
    event: Some("databases.[databaseId].tables.[tableId].rows.[rowId].update"),
    audit: Some(Audit { event: "rows.update", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: GROUPS,
    labels: Labels {
        usage_resource: "database/{request.databaseId}/table/{request.tableId}",
        abuse: WRITE_LIMITS,
        dry_run: true,
        log_refusals: true,
        before_auth: Some(crate::write::before_auth),
        before_abuse: Some(|context| Box::pin(crate::write::check_relationships(context, Api::Tables))),
        ..LABELS
    },
    summary: "Decrement row column",
    description: "/docs/references/tablesdb/decrement-row-column.md",
    group: "rows",
    auth: &["Session", "JWT", "Admin", "Key"],
    params: Params,
    responses: &[ok!("row")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        table_id,
        row_id,
        column,
        value,
        min,
        // Staged changes return the delta before commit.
        transaction_id,
    } = params;

    let mutation = Mutation {
        database_id,
        collection_id: table_id,
        document_id: row_id,
        key: column,
        value,
        bound: min,
        transaction_id,
    };

    numeric::change(context, Api::Tables, Change::Decrement, mutation).await
}
