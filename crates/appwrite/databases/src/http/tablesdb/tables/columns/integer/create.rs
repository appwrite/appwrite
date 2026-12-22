use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Group, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Field;

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("tableId", ProjectUid, "Table ID."),
    param!("key", Field::ProjectKey, "Column Key."),
    param!("required", Field::RequiredFlag, "Is column required?"),
    param!("min", Field::Int64Value { optional: true, example: "0" }, "Minimum value"),
    param!("max", Field::Int64Value { optional: true, example: "100" }, "Maximum value"),
    param!("default", Field::Int64Value { optional: true, example: "10" }, "Default value. Cannot be set when column is required."),
    param!("array", Field::OptionalStrictFlag, "Is column an array?"),
    param!("description", Field::Description, "Optional description for the column."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb/:databaseId/tables/:tableId/columns/integer",
    namespace: "tablesDB",
    name: "createIntegerColumn",
    sdk: "createIntegerColumn",
    scopes: &["tables.write", "collections.write", "columns.write", "attributes.write"],
    event: Some("databases.[databaseId].tables.[tableId].columns.[columnId].create"),
    audit: Some(Audit { event: "column.create", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Create integer column",
    description: "/docs/references/tablesdb/create-integer-column.md",
    group: "columns",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "columnInteger")],
    serve: Php,
);
