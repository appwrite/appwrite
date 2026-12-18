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
    param!("default", Field::DatetimeDefault { optional: true }, "Default value for the attribute in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. Cannot be set when attribute is required."),
    param!("array", Field::OptionalStrictFlag, "Is attribute an array?"),
    param!("description", Field::Description, "Optional description for the attribute."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases/:databaseId/collections/:collectionId/attributes/datetime",
    namespace: "databases",
    name: "createDatetimeAttribute",
    sdk: "createDatetimeAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].create"),
    audit: Some(Audit { event: "attribute.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Create datetime attribute",
    description: "/docs/references/databases/create-datetime-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "attributeDatetime")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.createDatetimeColumn" },
    serve: Php,
);
