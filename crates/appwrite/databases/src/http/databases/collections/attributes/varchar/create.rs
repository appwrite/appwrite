use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{Description, Required, Size, StrictFlag, TextDefault, VARCHAR_SIZE};
use crate::http::schema::columns::New;
use crate::http::schema::{self, AttributeKey};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    key: param!("key", AttributeKey, "Attribute Key."),
    size: param!("size", Size(VARCHAR_SIZE), "Attribute size for varchar attributes, in number of characters. Maximum size is 16381."),
    required: param!("required", Required, "Is attribute required?"),
    default: param!("default", TextDefault(true), "Default value for attribute when not provided. Cannot be set when attribute is required."),
    array: param!("array", StrictFlag, "Is attribute an array?"),
    encrypt: param!("encrypt", StrictFlag, "Toggle encryption for the attribute. Encryption enhances security by not storing any plain text values in the database. However, encrypted attributes cannot be queried."),
    description: param!("description", Description, "Optional description for the attribute."),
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
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, key, size, required, default, array, encrypt, description } = params;
    let new = New { kind: "varchar", size, key, required, default, array, encrypt, description };
    schema::columns::create(context, Api::Collections, &database_id, &collection_id, new).await
}
