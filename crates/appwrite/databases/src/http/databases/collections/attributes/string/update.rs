use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{Audit, Group, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Field;

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("collectionId", ProjectUid, "Collection ID. You can create a new table using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    param!("key", Field::ProjectKey, "Attribute Key."),
    param!("required", Field::RequiredFlag, "Is attribute required?"),
    param!("default", Field::TextDefault { optional: false }, "Default value for attribute when not provided. Cannot be set when attribute is required."),
    param!("size", Field::StringSize { optional: true }, "Maximum size of the string attribute."),
    param!("newKey", Field::NewKey, "New Attribute Key."),
    param!("description", Field::UpdateDescription, "Optional description for the attribute."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/databases/:databaseId/collections/:collectionId/attributes/string/:key",
    namespace: "databases",
    name: "updateStringAttribute",
    sdk: "updateStringAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].update"),
    audit: Some(Audit { event: "attribute.update", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Update string attribute",
    description: "/docs/references/databases/update-string-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "attributeString")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.updateStringColumn" },
    serve: Php,
);
