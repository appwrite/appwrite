use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::GROUPS;
use crate::LABELS;
use crate::http::database_fields::Field;

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("tableId", ProjectUid, "Table ID. You can create a new table using the TablesDB service [server integration](https://appwrite.io/docs/references/cloud/server-dart/tablesDB#createTable)."),
    param!("key", Field::ProjectIndexKey, "Index Key."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/tablesdb/:databaseId/tables/:tableId/indexes/:key",
    namespace: "tablesDB",
    name: "deleteColumnIndex",
    sdk: "deleteIndex",
    scopes: &["tables.write", "collections.write", "indexes.write"],
    event: Some("databases.[databaseId].tables.[tableId].indexes.[indexId].update"),
    audit: Some(Audit { event: "index.delete", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Delete index",
    description: "/docs/references/tablesdb/delete-index.md",
    group: "indexes",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Php,
);
