use appwrite_core::platform::params::{Bool, Uid};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::http::schema::{CatalogQueries, Resource};
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", Uid, "Database ID."),
    collection_id: param!("collectionId", Uid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    queries: param!("queries", CatalogQueries(Resource::Index, Api::Documents), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: key, type, status, attributes, error"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/documentsdb/:databaseId/collections/:collectionId/indexes",
    namespace: "documentsDB",
    name: "listDocumentsDBIndexes",
    sdk: "listIndexes",
    scopes: &["documentsdb.indexes.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..PRODUCT_LABELS },
    summary: "List indexes",
    description: "/docs/references/documentsdb/list-indexes.md",
    group: "indexes",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("indexList")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, queries, total } = params;

    queries.list(context, Some(&database_id), Some(&collection_id), total).await
}
