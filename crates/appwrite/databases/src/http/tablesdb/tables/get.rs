//! `GET /v1/tablesdb/:databaseId/tables/:tableId`.

use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::http::schema;
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/tablesdb/:databaseId/tables/:tableId",
    namespace: "tablesDB",
    name: "getTable",
    sdk: "getTable",
    scopes: &["tables.read", "collections.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Get table",
    description: "/docs/references/tablesdb/get-table.md",
    group: "tables",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[
        ok!("table"),
    ],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        // Both APIs look up the parent in the project catalog.
        table_id,
    } = params;

    let db = context.db()?;

    schema::get_collection(context, &db, Api::Tables, &database_id, &table_id).await
}
