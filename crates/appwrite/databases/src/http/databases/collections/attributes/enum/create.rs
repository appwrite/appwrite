use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{Description, EnumDefault, EnumElements, Required, StrictFlag};
use crate::http::schema::AttributeKey;
use crate::http::schema::formats::{New, create_enum};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID."),
    key: param!("key", AttributeKey, "Attribute Key."),
    elements: param!("elements", EnumElements(true), "Array of enum values."),
    required: param!("required", Required, "Is attribute required?"),
    default: param!("default", EnumDefault(true), "Default value for attribute when not provided. Cannot be set when attribute is required."),
    array: param!("array", StrictFlag, "Is attribute an array?"),
    description: param!("description", Description, "Optional description for the attribute."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases/:databaseId/collections/:collectionId/attributes/enum",
    namespace: "databases",
    name: "createEnumAttribute",
    sdk: "createEnumAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].create"),
    audit: Some(Audit { event: "attribute.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Create enum attribute",
    description: "/docs/references/databases/create-enum-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "attributeEnum")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.createEnumColumn" },
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, key, elements, required, default, array, description } = params;
    let new = New { key, required, default, array, description };
    create_enum(context, Api::Collections, &database_id, &collection_id, elements, new).await
}
