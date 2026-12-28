use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::DocumentBatch;
use crate::http::databases::collections::documents::bulk::{Target, upsert};
use crate::http::databases::collections::documents::get::TransactionId;
use crate::write::{WRITE_LIMITS, WriteDatabaseId};
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", WriteDatabaseId, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID."),
    rows: param!("rows", DocumentBatch(r#"[{"$id":"example1","username":"walter.obrien","email":"walter.obrien@example.com","fullName":"Walter O'Brien","age":30,"isAdmin":false}]"#), "Array of row data as JSON objects. May contain partial rows."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/tablesdb/:databaseId/tables/:tableId/rows",
    namespace: "tablesDB",
    name: "upsertRows",
    sdk: "upsertRows",
    scopes: &["rows.write", "documents.write"],
    audit: Some(Audit { event: "row.create", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/table/{request.tableId}", before_auth: Some(crate::write::bulk_before_auth), ..LABELS },
    summary: "Upsert rows",
    description: "/docs/references/tablesdb/upsert-rows.md",
    group: "rows",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "rowList")],
    sdk_aliases: &[],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, table_id, rows, transaction_id } = params;
    let target = Target { database_id, collection_id: table_id, transaction_id };
    upsert(context, Api::Tables, target, rows).await
}
