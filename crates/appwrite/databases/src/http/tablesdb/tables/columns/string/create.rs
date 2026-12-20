use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{Audit, Group, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Field;

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("tableId", ProjectUid, "Table ID. You can create a new table using the Database service [server integration](https://appwrite.io/docs/references/cloud/server-dart/tablesDB#createTable)."),
    param!("key", Field::ProjectKey, "Column Key."),
    param!("size", Field::StringSize { optional: false }, "Column size for text columns, in number of characters."),
    param!("required", Field::RequiredFlag, "Is column required?"),
    param!("default", Field::TextDefault { optional: true }, "Default value for column when not provided. Cannot be set when column is required."),
    param!("array", Field::OptionalStrictFlag, "Is column an array?"),
    param!("encrypt", Field::OptionalStrictFlag, "Toggle encryption for the column. Encryption enhances security by not storing any plain text values in the database. However, encrypted columns cannot be queried."),
    param!("description", Field::Description, "Optional description for the column."),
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
    serve: Php,
);
