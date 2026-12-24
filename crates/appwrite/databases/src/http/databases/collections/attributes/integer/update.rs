use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{Int64, Required, UpdateDescription};
use crate::http::schema::columns::Change;
use crate::http::schema::{self, AttributeKey, NewKey};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID."),
    key: param!("key", AttributeKey, "Attribute Key."),
    required: param!("required", Required, "Is attribute required?"),
    min: param!("min", Int64(true, "0"), "Minimum value"),
    max: param!("max", Int64(true, "100"), "Maximum value"),
    default: param!("default", Int64(false, "10"), "Default value. Cannot be set when attribute is required."),
    new_key: param!("newKey", NewKey, "New Attribute Key."),
    description: param!("description", UpdateDescription, "Optional description for the attribute."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/databases/:databaseId/collections/:collectionId/attributes/integer/:key",
    namespace: "databases",
    name: "updateIntegerAttribute",
    sdk: "updateIntegerAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].update"),
    audit: Some(Audit { event: "attribute.update", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Update integer attribute",
    description: "/docs/references/databases/update-integer-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "attributeInteger")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.updateIntegerColumn" },
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, key, required, min, max, default, new_key, description } = params;
    let change = Change {
        kind: "integer",
        format: "",
        elements: None,
        size: None,
        required,
        min,
        max,
        default: schema::numbers::default(default),
        new_key,
        description,
    };
    schema::columns::change(context, Api::Collections, &database_id, &collection_id, &key, change).await
}
