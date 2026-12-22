use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{BulkQueries, Field};
use crate::http::databases::collections::documents::bulk::{Target, delete};
use crate::http::databases::collections::documents::get::TransactionId;
use crate::write::{DELETE_LIMITS, WriteDatabaseId};
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", WriteDatabaseId, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID. You can create a new table using the Database service [server integration](https://appwrite.io/docs/references/cloud/server-dart/tablesDB#createTable)."),
    queries: param!("queries", BulkQueries(Field::RowQueries), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/tablesdb/:databaseId/tables/:tableId/rows",
    namespace: "tablesDB",
    name: "deleteRows",
    sdk: "deleteRows",
    scopes: &["rows.write", "documents.write"],
    audit: Some(Audit { event: "rows.delete", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: GROUPS,
    labels: Labels { abuse: DELETE_LIMITS, usage_resource: "database/{request.databaseId}/table/{request.tableId}", before_auth: Some(crate::write::bulk_before_auth), before_abuse: Some(|context| Box::pin(crate::write::check_relationships(context, Api::Tables))), ..LABELS },
    summary: "Delete rows",
    description: "/docs/references/tablesdb/delete-rows.md",
    group: "rows",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "rowList")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, table_id, queries, transaction_id } = params;
    let target = Target { database_id, collection_id: table_id, transaction_id };
    delete(context, Api::Tables, target, queries).await
}
