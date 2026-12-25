use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{Description, EnumDefault, EnumElements, Required, StrictFlag};
use crate::http::schema::AttributeKey;
use crate::http::schema::formats::{New, create_enum};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID."),
    key: param!("key", AttributeKey, "Column Key."),
    elements: param!("elements", EnumElements(true), "Array of enum values."),
    required: param!("required", Required, "Is column required?"),
    default: param!("default", EnumDefault(true), "Default value for column when not provided. Cannot be set when column is required."),
    array: param!("array", StrictFlag, "Is column an array?"),
    description: param!("description", Description, "Optional description for the column."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb/:databaseId/tables/:tableId/columns/enum",
    namespace: "tablesDB",
    name: "createEnumColumn",
    sdk: "createEnumColumn",
    scopes: &["tables.write", "collections.write", "columns.write", "attributes.write"],
    event: Some("databases.[databaseId].tables.[tableId].columns.[columnId].create"),
    audit: Some(Audit { event: "column.create", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Create enum column",
    description: "/docs/references/tablesdb/create-enum-column.md",
    group: "columns",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "columnEnum")],
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, table_id, key, elements, required, default, array, description } = params;
    let new = New { key, required, default, array, description };
    create_enum(context, Api::Tables, &database_id, &table_id, elements, new).await
}
