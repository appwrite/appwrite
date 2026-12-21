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
    param!("size", Field::StringSize { optional: false }, "Attribute size for text attributes, in number of characters."),
    param!("required", Field::RequiredFlag, "Is attribute required?"),
    param!("default", Field::TextDefault { optional: true }, "Default value for attribute when not provided. Cannot be set when attribute is required."),
    param!("array", Field::OptionalStrictFlag, "Is attribute an array?"),
    param!("encrypt", Field::OptionalStrictFlag, "Toggle encryption for the attribute. Encryption enhances security by not storing any plain text values in the database. However, encrypted attributes cannot be queried."),
    param!("description", Field::Description, "Optional description for the attribute."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases/:databaseId/collections/:collectionId/attributes/string",
    namespace: "databases",
    name: "createStringAttribute",
    sdk: "createStringAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].create"),
    audit: Some(Audit { event: "attribute.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Create string attribute",
    description: "/docs/references/databases/create-string-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "attributeString")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.createStringColumn" },
    serve: Php,
);
