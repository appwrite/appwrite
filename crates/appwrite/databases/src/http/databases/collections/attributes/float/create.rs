use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{Audit, Group, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Field;

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("collectionId", ProjectUid, "Collection ID."),
    param!("key", Field::ProjectKey, "Attribute Key."),
    param!("required", Field::RequiredFlag, "Is attribute required?"),
    param!("min", Field::FloatValue { optional: true, example: "0.0" }, "Minimum value."),
    param!("max", Field::FloatValue { optional: true, example: "100.0" }, "Maximum value."),
    param!("default", Field::FloatValue { optional: true, example: "10.5" }, "Default value. Cannot be set when required."),
    param!("array", Field::OptionalStrictFlag, "Is attribute an array?"),
    param!("description", Field::Description, "Optional description for the attribute."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases/:databaseId/collections/:collectionId/attributes/float",
    namespace: "databases",
    name: "createFloatAttribute",
    sdk: "createFloatAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].create"),
    audit: Some(Audit { event: "attribute.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Create float attribute",
    description: "/docs/references/databases/create-float-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "attributeFloat")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.createFloatColumn" },
    serve: Php,
);
