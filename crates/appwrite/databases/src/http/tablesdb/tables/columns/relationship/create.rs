use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{Description, NewOnDelete, Relation, StrictFlag};
use crate::http::schema::NewKey;
use crate::http::schema::relationships::{New, create};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID."),
    related: param!("relatedTableId", ProjectUid, "Related Table ID."),
    kind: param!("type", Relation, "Relationship type. Possible values are: oneToOne, oneToMany, manyToOne, manyToMany."),
    two_way: param!("twoWay", StrictFlag, "Is Two Way?"),
    key: param!("key", NewKey, "Column Key."),
    two_way_key: param!("twoWayKey", NewKey, "Two Way Column Key."),
    on_delete: param!("onDelete", NewOnDelete, "Delete constraint. Possible values are: cascade, restrict, setNull."),
    description: param!("description", Description, "Optional description for the column."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb/:databaseId/tables/:tableId/columns/relationship",
    namespace: "tablesDB",
    name: "createRelationshipColumn",
    sdk: "createRelationshipColumn",
    scopes: &["tables.write", "collections.write", "columns.write", "attributes.write"],
    event: Some("databases.[databaseId].tables.[tableId].columns.[columnId].create"),
    audit: Some(Audit { event: "column.create", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: &[Group::Api, Group::Database],
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Create relationship column",
    description: "/docs/references/tablesdb/create-relationship-column.md",
    group: "columns",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "columnRelationship")],
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, table_id, related, kind, two_way, key, two_way_key, on_delete, description } = params;
    let new = New { related, kind, two_way, key, two_way_key, on_delete, description };
    create(context, Api::Tables, &database_id, &table_id, new).await
}
