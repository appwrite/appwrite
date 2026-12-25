use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{BulkQueries, DocumentData, Field};
use crate::http::databases::collections::documents::bulk::{Target, update};
use crate::http::databases::collections::documents::get::TransactionId;
use crate::write::{WRITE_LIMITS, WriteDatabaseId};
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", WriteDatabaseId, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID."),
    data: param!("data", DocumentData(r#"{"username":"walter.obrien","email":"walter.obrien@example.com","fullName":"Walter O'Brien","age":33,"isAdmin":false}"#), "Row data as JSON object. Include only column and value pairs to be updated."),
    queries: param!("queries", BulkQueries(Field::DocumentQueries { example: false }), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/tablesdb/:databaseId/tables/:tableId/rows",
    namespace: "tablesDB",
    name: "updateRows",
    sdk: "updateRows",
    scopes: &["rows.write", "documents.write"],
    audit: Some(Audit { event: "rows.update", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/table/{request.tableId}", before_auth: Some(crate::write::bulk_before_auth), ..LABELS },
    summary: "Update rows",
    description: "/docs/references/tablesdb/update-rows.md",
    group: "rows",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "rowList")],
    request_examples: serde_json::json!({
        "updateSelected": {
            "summary": "Update explicitly selected rows",
            "value": {
                "data": {"username": "walter.obrien"},
                "queries": [r#"{"method":"equal","attribute":"$id","values":["<ROW_ID>"]}"#],
            },
        },
    }),
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, table_id, data, queries, transaction_id } = params;
    let target = Target { database_id, collection_id: table_id, transaction_id };
    update(context, Api::Tables, target, data, queries).await
}
