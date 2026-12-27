use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{DatetimeDefault, Description, Required, StrictFlag};
use crate::http::schema::columns::Column;
use crate::http::schema::{self, AttributeKey};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#createCollection)."),
    key: param!("key", AttributeKey, "Attribute Key."),
    required: param!("required", Required, "Is attribute required?"),
    default: param!("default", DatetimeDefault(true), "Default value for the attribute in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. Cannot be set when attribute is required."),
    array: param!("array", StrictFlag, "Is attribute an array?"),
    description: param!("description", Description, "Optional description for the attribute."),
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
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, key, required, default, array, description } = params;
    let column = Column {
        kind: "datetime",
        size: 0,
        format: None,
        filters: vec!["datetime"],
        key,
        required,
        default,
        array,
        description,
    };
    schema::columns::add(context, Api::Collections, &database_id, &collection_id, column).await
}
