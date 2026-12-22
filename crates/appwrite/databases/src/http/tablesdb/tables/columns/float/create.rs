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
    param!("min", Field::FloatValue { optional: true, example: "0.0" }, "Minimum value"),
    param!("max", Field::FloatValue { optional: true, example: "100.0" }, "Maximum value"),
    param!("default", Field::FloatValue { optional: true, example: "10.5" }, "Default value. Cannot be set when required."),
    param!("array", Field::OptionalStrictFlag, "Is column an array?"),
    param!("description", Field::Description, "Optional description for the column."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb/:databaseId/tables/:tableId/columns/float",
    namespace: "tablesDB",
    name: "createFloatColumn",
    sdk: "createFloatColumn",
    scopes: &["tables.write", "collections.write", "columns.write", "attributes.write"],
    event: Some("databases.[databaseId].tables.[tableId].columns.[columnId].create"),
    audit: Some(Audit { event: "column.create", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Create float column",
    description: "/docs/references/tablesdb/create-float-column.md",
    group: "columns",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "columnFloat")],
    serve: Php,
);
