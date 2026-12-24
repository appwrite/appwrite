use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{OnDelete, UpdateDescription};
use crate::http::schema::relationships::{Changes, update};
use crate::http::schema::{AttributeKey, NewKey};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID."),
    key: param!("key", AttributeKey, "Attribute Key."),
    on_delete: param!("onDelete", OnDelete(false), "Delete constraint. Possible values are: cascade, restrict, setNull."),
    new_key: param!("newKey", NewKey, "New Attribute Key."),
    description: param!("description", UpdateDescription, "Optional description for the attribute."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/databases/:databaseId/collections/:collectionId/attributes/relationship/:key",
    namespace: "databases",
    aliases: &["/v1/databases/:databaseId/collections/:collectionId/attributes/:key/relationship"],
    name: "updateRelationshipAttribute",
    sdk: "updateRelationshipAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].update"),
    audit: Some(Audit { event: "attribute.update", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Update relationship attribute",
    description: "/docs/references/databases/update-relationship-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "attributeRelationship")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.updateRelationshipColumn" },
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, key, on_delete, new_key, description } = params;
    let changes = Changes { on_delete, new_key, description };
    update(context, Api::Collections, &database_id, &collection_id, &key, changes).await
}
