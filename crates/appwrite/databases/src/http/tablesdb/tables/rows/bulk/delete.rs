use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::http::database_fields::Field;
use crate::write::DELETE_LIMITS;
use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("tableId", ProjectUid, "Table ID. You can create a new table using the Database service [server integration](https://appwrite.io/docs/references/cloud/server-dart/tablesDB#createTable)."),
    param!("queries", Field::RowQueries, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long."),
    param!("transactionId", Field::ProjectTransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/tablesdb/:databaseId/tables/:tableId/rows",
    namespace: "tablesDB",
    name: "deleteRows",
    sdk: "deleteRows",
    scopes: &["rows.write", "documents.write"],
    audit: Some(Audit { event: "rows.delete", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: GROUPS,
    labels: Labels { abuse: DELETE_LIMITS, usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Delete rows",
    description: "/docs/references/tablesdb/delete-rows.md",
    group: "rows",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "rowList")],
    serve: Php,
);
