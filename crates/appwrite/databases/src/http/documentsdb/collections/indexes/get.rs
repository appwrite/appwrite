use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::http::schema::{self, ProductKey};
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", Uid, "Database ID."),
    collection_id: param!("collectionId", Uid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    key: param!("key", ProductKey, "Index Key."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/documentsdb/:databaseId/collections/:collectionId/indexes/:key",
    namespace: "documentsDB",
    name: "getDocumentsDBIndex",
    sdk: "getIndex",
    scopes: &["documentsdb.indexes.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..PRODUCT_LABELS },
    summary: "Get index",
    description: "/docs/references/documentsdb/get-index.md",
    group: "indexes",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("index")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, key } = params;

    schema::get_index(&context.db()?, Api::Documents, &database_id, &collection_id, &key).await
}
