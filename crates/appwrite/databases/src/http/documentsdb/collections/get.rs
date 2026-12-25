use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::http::schema;
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", Uid, "Database ID."),
    collection_id: param!("collectionId", Uid, "Collection ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/documentsdb/:databaseId/collections/:collectionId",
    namespace: "documentsDB",
    name: "getDocumentsDBCollection",
    sdk: "getCollection",
    scopes: &["documentsdb.collections.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..PRODUCT_LABELS },
    summary: "Get collection",
    description: "/docs/references/documentsdb/get-collection.md",
    group: "collections",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("collection")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;

    schema::get_collection(context, &db, Api::Documents, &params.database_id, &params.collection_id).await
}
