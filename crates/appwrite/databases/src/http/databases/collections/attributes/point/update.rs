use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{Audit, Group, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Field;

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#createCollection)."),
    param!("key", Field::ProjectKey, "Attribute Key."),
    param!("required", Field::RequiredFlag, "Is attribute required?"),
    param!("default", Field::SpatialDefault("Point"), "Default value for attribute when not provided, array of two numbers [longitude, latitude], representing a single coordinate. Cannot be set when attribute is required."),
    param!("newKey", Field::NewKey, "New attribute key."),
    param!("description", Field::UpdateDescription, "Optional description for the attribute."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/databases/:databaseId/collections/:collectionId/attributes/point/:key",
    namespace: "databases",
    name: "updatePointAttribute",
    sdk: "updatePointAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].update"),
    audit: Some(Audit { event: "attribute.update", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Update point attribute",
    description: "/docs/references/databases/update-point-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "attributePoint")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.updatePointColumn" },
    serve: Php,
);
