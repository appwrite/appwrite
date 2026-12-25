use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{EnumDefault, EnumElements, Required, UpdateDescription};
use crate::http::schema::formats::{Changes, update_enum};
use crate::http::schema::{AttributeKey, NewKey};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID."),
    key: param!("key", AttributeKey, "Attribute Key."),
    elements: param!("elements", EnumElements(false), "Updated list of enum values."),
    required: param!("required", Required, "Is attribute required?"),
    default: param!("default", EnumDefault(false), "Default value for attribute when not provided. Cannot be set when attribute is required."),
    new_key: param!("newKey", NewKey, "New Attribute Key."),
    description: param!("description", UpdateDescription, "Optional description for the attribute."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/databases/:databaseId/collections/:collectionId/attributes/enum/:key",
    namespace: "databases",
    name: "updateEnumAttribute",
    sdk: "updateEnumAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].update"),
    audit: Some(Audit { event: "attribute.update", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Update enum attribute",
    description: "/docs/references/databases/update-enum-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "attributeEnum")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.updateEnumColumn" },
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, key, elements, required, default, new_key, description } = params;
    let changes = Changes { required, default, new_key, description };
    update_enum(context, Api::Collections, &database_id, &collection_id, &key, elements, changes).await
}
