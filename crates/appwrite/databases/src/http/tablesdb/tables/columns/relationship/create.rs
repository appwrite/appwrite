use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Group, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Field;

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("tableId", ProjectUid, "Table ID."),
    param!("relatedTableId", ProjectUid, "Related Table ID."),
    param!("type", Field::RelationshipType, "Relationship type. Possible values are: oneToOne, oneToMany, manyToOne, manyToMany."),
    param!("twoWay", Field::OptionalStrictFlag, "Is Two Way?"),
    param!("key", Field::NewKey, "Column Key."),
    param!("twoWayKey", Field::NewKey, "Two Way Column Key."),
    param!("onDelete", Field::OnDelete { create: true, nullable: false }, "Delete constraint. Possible values are: cascade, restrict, setNull."),
    param!("description", Field::Description, "Optional description for the column."),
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
    serve: Php,
);
