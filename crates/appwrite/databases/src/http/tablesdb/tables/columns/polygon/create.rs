use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{Description, Required, SpatialDefault};
use crate::http::schema::AttributeKey;
use crate::http::schema::spatial::{Kind, New, create};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID. You can create a new table using the TablesDB service [server integration](https://appwrite.io/docs/references/cloud/server-dart/tablesDB#createTable)."),
    key: param!("key", AttributeKey, "Column Key."),
    required: param!("required", Required, "Is column required?"),
    default: param!("default", SpatialDefault(Kind::Polygon), "Default value for column when not provided, three-dimensional array where the outer array holds one or more linear rings, [[[longitude, latitude], …], …], the first ring is the exterior boundary, any additional rings are interior holes, and each ring must start and end with the same coordinate pair. Cannot be set when column is required."),
    description: param!("description", Description, "Optional description for the column."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb/:databaseId/tables/:tableId/columns/polygon",
    namespace: "tablesDB",
    name: "createPolygonColumn",
    sdk: "createPolygonColumn",
    scopes: &["tables.write", "collections.write", "columns.write", "attributes.write"],
    event: Some("databases.[databaseId].tables.[tableId].columns.[columnId].create"),
    audit: Some(Audit { event: "column.create", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Create polygon column",
    description: "/docs/references/tablesdb/create-polygon-column.md",
    group: "columns",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "columnPolygon")],
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, table_id, key, required, default, description } = params;
    let new = New { key, required, default, description };
    create(context, Api::Tables, &database_id, &table_id, Kind::Polygon, new).await
}
