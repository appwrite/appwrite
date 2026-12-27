use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::schema::{self, NamedKey};
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", Uid, "Database ID."),
    collection_id: param!("collectionId", Uid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    key: param!("key", NamedKey, "Index Key."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/documentsdb/:databaseId/collections/:collectionId/indexes/:key",
    namespace: "documentsDB",
    name: "deleteDocumentsDBIndex",
    sdk: "deleteIndex",
    scopes: &["documentsdb.indexes.write"],
    event: Some("databases.[databaseId].collections.[collectionId].indexes.[indexId].update"),
    audit: Some(Audit { event: "index.delete", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..PRODUCT_LABELS },
    summary: "Delete index",
    description: "/docs/references/documentsdb/delete-index.md",
    group: "indexes",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, key } = params;
    schema::indexes::delete(context, Api::Documents, &database_id, &collection_id, &key).await
}
