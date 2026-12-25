use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{Required, SpatialDefault, UpdateDescription};
use crate::http::schema::spatial::{Changes, Kind, update};
use crate::http::schema::{AttributeKey, NewKey};
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#createCollection)."),
    key: param!("key", AttributeKey, "Attribute Key."),
    required: param!("required", Required, "Is attribute required?"),
    default: param!("default", SpatialDefault(Kind::Polygon), "Default value for attribute when not provided, three-dimensional array where the outer array holds one or more linear rings, [[[longitude, latitude], …], …], the first ring is the exterior boundary, any additional rings are interior holes, and each ring must start and end with the same coordinate pair. Cannot be set when attribute is required."),
    new_key: param!("newKey", NewKey, "New attribute key."),
    description: param!("description", UpdateDescription, "Optional description for the attribute."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/databases/:databaseId/collections/:collectionId/attributes/polygon/:key",
    namespace: "databases",
    name: "updatePolygonAttribute",
    sdk: "updatePolygonAttribute",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].attributes.[attributeId].update"),
    audit: Some(Audit { event: "attribute.update", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Update polygon attribute",
    description: "/docs/references/databases/update-polygon-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "attributePolygon")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.updatePolygonColumn" },
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, key, required, default, new_key, description } = params;
    let changes = Changes { required, default, new_key, description };
    update(context, Api::Collections, &database_id, &collection_id, &key, Kind::Polygon, changes).await
}
