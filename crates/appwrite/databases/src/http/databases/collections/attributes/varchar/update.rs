use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{Required, TextDefault, UpdateDescription, UpdateSize, VARCHAR_SIZE};
use crate::http::schema::columns::Changes;
use crate::http::schema::{self, AttributeKey, NewKey};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    key: param!("key", AttributeKey, "Attribute Key."),
    required: param!("required", Required, "Is attribute required?"),
    default: param!("default", TextDefault(false), "Default value for attribute when not provided. Cannot be set when attribute is required."),
    size: param!("size", UpdateSize(VARCHAR_SIZE), "Maximum size of the varchar attribute."),
    new_key: param!("newKey", NewKey, "New Attribute Key."),
    description: param!("description", UpdateDescription, "Optional description for the attribute."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/databases/:databaseId/collections/:collectionId/attributes/varchar/:key",
    namespace: "databases",
    name: "updateVarcharAttribute",
    sdk: "updateVarcharAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].update"),
    audit: Some(Audit { event: "attribute.update", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Update varchar attribute",
    description: "/docs/references/databases/update-varchar-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "attributeVarchar")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.updateVarcharColumn" },
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, key, required, default, size, new_key, description } = params;
    let changes = Changes { kind: "varchar", size, required, default, new_key, description };
    schema::columns::update(context, Api::Collections, &database_id, &collection_id, &key, changes).await
}
