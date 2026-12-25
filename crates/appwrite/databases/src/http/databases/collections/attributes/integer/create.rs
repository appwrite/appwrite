use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{Description, Int64, Required, StrictFlag};
use crate::http::schema::numbers::{Kind, New};
use crate::http::schema::{self, AttributeKey};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID."),
    key: param!("key", AttributeKey, "Attribute Key."),
    required: param!("required", Required, "Is attribute required?"),
    min: param!("min", Int64(true, "0"), "Minimum value"),
    max: param!("max", Int64(true, "100"), "Maximum value"),
    default: param!("default", Int64(true, "10"), "Default value. Cannot be set when attribute is required."),
    array: param!("array", StrictFlag, "Is attribute an array?"),
    description: param!("description", Description, "Optional description for the attribute."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases/:databaseId/collections/:collectionId/attributes/integer",
    namespace: "databases",
    name: "createIntegerAttribute",
    sdk: "createIntegerAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].create"),
    audit: Some(Audit { event: "attribute.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Create integer attribute",
    description: "/docs/references/databases/create-integer-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "attributeInteger")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.createIntegerColumn" },
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, key, required, min, max, default, array, description } = params;
    let new = New { key, required, min, max, default, array, description };
    schema::numbers::create(context, Api::Collections, &database_id, &collection_id, Kind::Integer, new).await
}
