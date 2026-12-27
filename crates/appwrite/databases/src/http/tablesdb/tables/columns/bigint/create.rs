use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{Description, Int64, Required, StrictFlag};
use crate::http::schema::numbers::{Kind, New};
use crate::http::schema::{self, AttributeKey};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID."),
    key: param!("key", AttributeKey, "Column Key."),
    required: param!("required", Required, "Is column required?"),
    min: param!("min", Int64(true, "0"), "Minimum value"),
    max: param!("max", Int64(true, "1000000"), "Maximum value"),
    default: param!("default", Int64(true, "0"), "Default value. Cannot be set when column is required."),
    array: param!("array", StrictFlag, "Is column an array?"),
    description: param!("description", Description, "Optional description for the column."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb/:databaseId/tables/:tableId/columns/bigint",
    namespace: "tablesDB",
    name: "createBigIntColumn",
    sdk: "createBigIntColumn",
    scopes: &["tables.write", "collections.write", "columns.write", "attributes.write"],
    event: Some("databases.[databaseId].tables.[tableId].columns.[columnId].create"),
    audit: Some(Audit { event: "column.create", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Create bigint column",
    description: "/docs/references/tablesdb/create-bigint-column.md",
    group: "columns",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "columnBigint")],
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, table_id, key, required, min, max, default, array, description } = params;
    let new = New { key, required, min, max, default, array, description };
    schema::numbers::create(context, Api::Tables, &database_id, &table_id, Kind::BigInteger, new).await
}
