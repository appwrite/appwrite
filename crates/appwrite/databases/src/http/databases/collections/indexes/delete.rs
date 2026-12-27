use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::schema::{self, AttributeKey};
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    key: param!("key", AttributeKey, "Index Key."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/databases/:databaseId/collections/:collectionId/indexes/:key",
    namespace: "databases",
    name: "deleteIndex",
    sdk: "deleteIndex",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].indexes.[indexId].update"),
    audit: Some(Audit { event: "index.delete", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Delete index",
    description: "/docs/references/databases/delete-index.md",
    group: "indexes",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.deleteIndex" },
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, key } = params;
    schema::indexes::delete(context, Api::Collections, &database_id, &collection_id, &key).await
}
