use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{Audit, Group, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Field;

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("collectionId", ProjectUid, "Collection ID."),
    param!("relatedCollectionId", ProjectUid, "Related Collection ID."),
    param!("type", Field::RelationshipType, "Relationship type. Possible values are: oneToOne, oneToMany, manyToOne, manyToMany."),
    param!("twoWay", Field::OptionalStrictFlag, "Is Two Way?"),
    param!("key", Field::NewKey, "Attribute Key."),
    param!("twoWayKey", Field::NewKey, "Two Way Attribute Key."),
    param!("onDelete", Field::OnDelete { create: true, nullable: false }, "Delete constraint. Possible values are: cascade, restrict, setNull."),
    param!("description", Field::Description, "Optional description for the attribute."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases/:databaseId/collections/:collectionId/attributes/relationship",
    namespace: "databases",
    name: "createRelationshipAttribute",
    sdk: "createRelationshipAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].create"),
    audit: Some(Audit { event: "attribute.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Create relationship attribute",
    description: "/docs/references/databases/create-relationship-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "attributeRelationship")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.createRelationshipColumn" },
    serve: Php,
);
