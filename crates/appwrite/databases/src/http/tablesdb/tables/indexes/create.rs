use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;
use utopia_query::schema::IndexType;

use crate::http::database_fields::Field;
use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("tableId", ProjectUid, "Table ID. You can create a new table using the Database service [server integration](https://appwrite.io/docs/references/cloud/server-dart/tablesDB#createTable)."),
    param!("key", Field::IndexCreateKey, "Index Key."),
    param!("type", Field::IndexType("TablesDBIndexType", &[IndexType::Key, IndexType::Fulltext, IndexType::Unique, IndexType::Spatial, IndexType::Trigram]), "Index type."),
    param!("columns", Field::IndexAttributes { project: true, example: r#"["username"]"# }, "Array of columns to index. Maximum of 100 columns are allowed, each 32 characters long."),
    param!("orders", Field::IndexOrders, "Array of index orders. Maximum of 100 orders are allowed."),
    param!("lengths", Field::IndexLengths, "Length of index. Maximum of 100"),
    param!("description", Field::Description, "Optional description for the index."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb/:databaseId/tables/:tableId/indexes",
    namespace: "tablesDB",
    name: "createColumnIndex",
    sdk: "createIndex",
    scopes: &["tables.write", "collections.write", "indexes.write"],
    event: Some("databases.[databaseId].tables.[tableId].indexes.[indexId].create"),
    audit: Some(Audit { event: "index.create", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Create index",
    description: "/docs/references/tablesdb/create-index.md",
    group: "indexes",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(202, "columnIndex")],
    serve: Php,
);
