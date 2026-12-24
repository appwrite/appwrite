use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{OnDelete, UpdateDescription};
use crate::http::schema::relationships::{Changes, update};
use crate::http::schema::{AttributeKey, NewKey};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID."),
    key: param!("key", AttributeKey, "Column Key."),
    on_delete: param!("onDelete", OnDelete(true), "Delete constraint. Possible values are: cascade, restrict, setNull."),
    new_key: param!("newKey", NewKey, "New Column Key."),
    description: param!("description", UpdateDescription, "Optional description for the column."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/tablesdb/:databaseId/tables/:tableId/columns/relationship/:key",
    namespace: "tablesDB",
    aliases: &["/v1/tablesdb/:databaseId/tables/:tableId/columns/:key/relationship"],
    name: "updateRelationshipColumn",
    sdk: "updateRelationshipColumn",
    scopes: &["tables.write", "collections.write", "columns.write", "attributes.write"],
    event: Some("databases.[databaseId].tables.[tableId].columns.[columnId].update"),
    audit: Some(Audit { event: "column.update", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Update relationship column",
    description: "/docs/references/tablesdb/update-relationship-column.md",
    group: "columns",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "columnRelationship")],
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, table_id, key, on_delete, new_key, description } = params;
    let changes = Changes { on_delete, new_key, description };
    update(context, Api::Tables, &database_id, &table_id, &key, changes).await
}
