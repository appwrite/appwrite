use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{Audit, Group, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Field;

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    param!("key", Field::ProjectKey, "Attribute Key."),
    param!("size", Field::VarcharSize { optional: false }, "Attribute size for varchar attributes, in number of characters. Maximum size is 16381."),
    param!("required", Field::RequiredFlag, "Is attribute required?"),
    param!("default", Field::TextDefault { optional: true }, "Default value for attribute when not provided. Cannot be set when attribute is required."),
    param!("array", Field::OptionalStrictFlag, "Is attribute an array?"),
    param!("encrypt", Field::OptionalStrictFlag, "Toggle encryption for the attribute. Encryption enhances security by not storing any plain text values in the database. However, encrypted attributes cannot be queried."),
    param!("description", Field::Description, "Optional description for the attribute."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases/:databaseId/collections/:collectionId/attributes/varchar",
    namespace: "databases",
    name: "createVarcharAttribute",
    sdk: "createVarcharAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].create"),
    audit: Some(Audit { event: "attribute.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Create varchar attribute",
    description: "/docs/references/databases/create-varchar-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "attributeVarchar")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.createVarcharColumn" },
    serve: Php,
);
