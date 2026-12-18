use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::http::database_fields::Field;
use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("tableId", ProjectUid, "Table ID."),
    param!("key", Field::ProjectKey, "Column Key."),
    param!("required", Field::RequiredFlag, "Is column required?"),
    param!("default", Field::DatetimeDefault { optional: true }, "Default value for the column in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. Cannot be set when column is required."),
    param!("array", Field::OptionalStrictFlag, "Is column an array?"),
    param!("description", Field::Description, "Optional description for the column."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb/:databaseId/tables/:tableId/columns/datetime",
    namespace: "tablesDB",
    name: "createDatetimeColumn",
    sdk: "createDatetimeColumn",
    scopes: &["tables.write", "collections.write", "columns.write", "attributes.write"],
    event: Some("databases.[databaseId].tables.[tableId].columns.[columnId].create"),
    audit: Some(Audit { event: "column.create", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Create datetime column",
    description: "/docs/references/tablesdb/create-datetime-column.md",
    group: "columns",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "columnDatetime")],
    serve: Php,
);
