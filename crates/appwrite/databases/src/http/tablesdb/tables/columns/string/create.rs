use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{Description, Required, STRING_SIZE, Size, StrictFlag, TextDefault};
use crate::http::schema::columns::New;
use crate::http::schema::{self, AttributeKey};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID. You can create a new table using the Database service [server integration](https://appwrite.io/docs/references/cloud/server-dart/tablesDB#createTable)."),
    key: param!("key", AttributeKey, "Column Key."),
    size: param!("size", Size(STRING_SIZE), "Column size for text columns, in number of characters."),
    required: param!("required", Required, "Is column required?"),
    default: param!("default", TextDefault(true), "Default value for column when not provided. Cannot be set when column is required."),
    array: param!("array", StrictFlag, "Is column an array?"),
    encrypt: param!("encrypt", StrictFlag, "Toggle encryption for the column. Encryption enhances security by not storing any plain text values in the database. However, encrypted columns cannot be queried."),
    description: param!("description", Description, "Optional description for the column."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb/:databaseId/tables/:tableId/columns/string",
    namespace: "tablesDB",
    name: "createStringColumn",
    sdk: "createStringColumn",
    scopes: &["tables.write", "collections.write", "columns.write", "attributes.write"],
    event: Some("databases.[databaseId].tables.[tableId].columns.[columnId].create"),
    audit: Some(Audit { event: "column.create", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Create string column",
    description: "/docs/references/tablesdb/create-string-column.md",
    group: "columns",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "columnString")],
    sdk_options: SdkOptions::Deprecated { since: "1.9.0", replacement: "tablesDB.createTextColumn" },
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, table_id, key, size, required, default, array, encrypt, description } = params;
    let new = New { kind: "string", size, key, required, default, array, encrypt, description };
    schema::columns::create(context, Api::Tables, &database_id, &table_id, new).await
}
