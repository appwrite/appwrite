//! `GET /v1/tablesdb/:databaseId/tables/:tableId/columns/:key`.

use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::http::schema::{self, AttributeKey};
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID."),
    key: param!("key", AttributeKey, "Column Key."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/tablesdb/:databaseId/tables/:tableId/columns/:key",
    namespace: "tablesDB",
    name: "getColumn",
    sdk: "getColumn",
    scopes: &["tables.read", "collections.read", "columns.read", "attributes.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Get column",
    description: "/docs/references/tablesdb/get-column.md",
    group: "columns",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[
        ok!("columnBoolean"),
        ok!("columnBigint"),
        ok!("columnInteger"),
        ok!("columnFloat"),
        ok!("columnEmail"),
        ok!("columnEnum"),
        ok!("columnUrl"),
        ok!("columnIp"),
        ok!("columnDatetime"),
        ok!("columnRelationship"),
        ok!("columnPoint"),
        ok!("columnLine"),
        ok!("columnPolygon"),
        ok!("columnVarchar"),
        ok!("columnText"),
        ok!("columnMediumtext"),
        ok!("columnLongtext"),
        ok!("columnString"),
    ],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        // Both APIs look up the parent in the project catalog.
        table_id,
        key,
    } = params;

    let db = context.db()?;

    schema::get_attribute(context, &db, Api::Tables, &database_id, &table_id, &key).await
}
