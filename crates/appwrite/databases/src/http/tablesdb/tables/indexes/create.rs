use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};
use utopia_query::schema::IndexType;

use crate::http::database_fields::{Description, IndexColumns, IndexKind, IndexLengths, IndexOrders};
use crate::http::schema::indexes::New;
use crate::http::schema::{self, IndexKey};
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID. You can create a new table using the Database service [server integration](https://appwrite.io/docs/references/cloud/server-dart/tablesDB#createTable)."),
    key: param!("key", IndexKey, "Index Key."),
    kind: param!("type", IndexKind("TablesDBIndexType", &[IndexType::Key, IndexType::Fulltext, IndexType::Unique, IndexType::Spatial, IndexType::Trigram]), "Index type."),
    columns: param!("columns", IndexColumns(r#"["username"]"#), "Array of columns to index. Maximum of 100 columns are allowed, each 32 characters long."),
    orders: param!("orders", IndexOrders, "Array of index orders. Maximum of 100 orders are allowed."),
    lengths: param!("lengths", IndexLengths, "Length of index. Maximum of 100"),
    description: param!("description", Description, "Optional description for the index."),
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
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, table_id, key, kind, columns, orders, lengths, description } = params;
    let new = New { key, kind, columns, orders, lengths, description };
    schema::indexes::create(context, Api::Tables, &database_id, &table_id, new).await
}
