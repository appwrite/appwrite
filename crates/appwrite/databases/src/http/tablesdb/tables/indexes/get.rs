//! `GET /v1/tablesdb/:databaseId/tables/:tableId/indexes/:key`.

use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::Api;
use crate::http::schema;
use crate::http::schema::IndexKey;
use crate::{GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID. You can create a new table using the Database service [server integration](https://appwrite.io/docs/references/cloud/server-dart/tablesDB#createTable)."),
    key: param!("key", IndexKey, "Index Key."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/tablesdb/:databaseId/tables/:tableId/indexes/:key",
    namespace: "tablesDB",
    name: "getColumnIndex",
    sdk: "getIndex",
    scopes: &["tables.read", "collections.read", "indexes.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Get index",
    description: "/docs/references/tablesdb/get-index.md",
    group: "indexes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[ok!("columnIndex")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        table_id,
        // Index keys use the project UID length limit.
        key,
    } = params;

    let db = context.db()?;

    schema::get_index(&db, Api::Tables, &database_id, &table_id, &key).await
}
