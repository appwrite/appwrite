use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{Int64, Required, UpdateDescription};
use crate::http::schema::columns::Change;
use crate::http::schema::{self, AttributeKey, NewKey};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID."),
    key: param!("key", AttributeKey, "Column Key."),
    required: param!("required", Required, "Is column required?"),
    min: param!("min", Int64(true, "0"), "Minimum value"),
    max: param!("max", Int64(true, "100"), "Maximum value"),
    default: param!("default", Int64(false, "10"), "Default value. Cannot be set when column is required."),
    new_key: param!("newKey", NewKey, "New Column Key."),
    description: param!("description", UpdateDescription, "Optional description for the column."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/tablesdb/:databaseId/tables/:tableId/columns/integer/:key",
    namespace: "tablesDB",
    name: "updateIntegerColumn",
    sdk: "updateIntegerColumn",
    scopes: &["tables.write", "collections.write", "columns.write", "attributes.write"],
    event: Some("databases.[databaseId].tables.[tableId].columns.[columnId].update"),
    audit: Some(Audit { event: "column.update", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Update integer column",
    description: "/docs/references/tablesdb/update-integer-column.md",
    group: "columns",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "columnInteger")],
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, table_id, key, required, min, max, default, new_key, description } = params;
    let change = Change {
        kind: "integer",
        format: "",
        elements: None,
        size: None,
        required,
        min,
        max,
        default: schema::numbers::default(default),
        new_key,
        description,
    };
    schema::columns::change(context, Api::Tables, &database_id, &table_id, &key, change).await
}
