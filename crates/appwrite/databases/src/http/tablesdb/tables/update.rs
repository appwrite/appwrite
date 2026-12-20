use appwrite_core::platform::params::{Bool, ProjectUid};
use appwrite_core::platform::{Audit, Group, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Field;

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("tableId", ProjectUid, "Table ID."),
    param!("name", Field::UpdateName { optional: true }, "Table name. Max length: 128 chars."),
    param!("permissions", Field::CollectionPermissions { nullable: true }, "An array of permission strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    param!("rowSecurity", Field::UpdateSecurity, "Enables configuring permissions for individual rows. A user needs one of row or table-level permissions to access a row. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    param!("enabled", Field::UpdateEnabled, "Is table enabled? When set to 'disabled', users cannot access the table but Server SDKs with and API key can still read and write to the table. No data is lost when this is toggled."),
    param!("purge", Bool(false), "When true, purge all cached list responses for this table as part of the update. Use this to force readers to see fresh data immediately instead of waiting for the cache TTL to expire."),
    param!("description", Field::UpdateDescription, "Optional description for the table."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/tablesdb/:databaseId/tables/:tableId",
    namespace: "tablesDB",
    name: "updateTable",
    sdk: "updateTable",
    scopes: &["tables.write", "collections.write"],
    event: Some("databases.[databaseId].tables.[tableId].update"),
    audit: Some(Audit { event: "table.update", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Update table",
    description: "/docs/references/tablesdb/update-table.md",
    group: "tables",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "table")],
    serve: Php,
);
