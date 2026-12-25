use appwrite_core::platform::params::{Bool, ProjectUid};
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{
    CollectionPermissions, UpdateDescription, UpdateEnabled, UpdateName, UpdateSecurity,
};
use crate::http::schema;
use crate::http::schema::collections::Changes;
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID."),
    name: param!("name", UpdateName, "Table name. Max length: 128 chars."),
    permissions: param!("permissions", CollectionPermissions, "An array of permission strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    row_security: param!("rowSecurity", UpdateSecurity, "Enables configuring permissions for individual rows. A user needs one of row or table-level permissions to access a row. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    enabled: param!("enabled", UpdateEnabled, "Is table enabled? When set to 'disabled', users cannot access the table but Server SDKs with and API key can still read and write to the table. No data is lost when this is toggled."),
    purge: param!("purge", Bool(false), "When true, purge all cached list responses for this table as part of the update. Use this to force readers to see fresh data immediately instead of waiting for the cache TTL to expire."),
    description: param!("description", UpdateDescription, "Optional description for the table."),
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
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, table_id, name, permissions, row_security, enabled, purge, description } = params;
    let changes = Changes { name, permissions, security: row_security, enabled, description, dimension: None, purge };
    schema::collections::update(context, Api::Tables, &database_id, &table_id, changes).await
}
