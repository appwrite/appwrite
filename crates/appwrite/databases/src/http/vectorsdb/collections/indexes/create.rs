use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};
use utopia_query::schema::IndexType;

use crate::http::database_fields::{Description, IndexKind, IndexLengths, IndexOrders, ProductIndexColumns};
use crate::http::schema::indexes::New;
use crate::http::schema::{self, ProductKey};
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", Uid, "Database ID."),
    collection_id: param!("collectionId", Uid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    key: param!("key", ProductKey, "Index Key."),
    kind: param!("type", IndexKind("VectorsDBIndexType", &[IndexType::HnswEuclidean, IndexType::HnswDot, IndexType::HnswCosine, IndexType::Object, IndexType::Key, IndexType::Unique]), "Index type."),
    columns: param!("attributes", ProductIndexColumns(r#"["embeddings"]"#), "Array of attributes to index. Maximum of 100 attributes are allowed, each 32 characters long."),
    orders: param!("orders", IndexOrders, "Array of index orders. Maximum of 100 orders are allowed."),
    lengths: param!("lengths", IndexLengths, "Length of index. Maximum of 100"),
    description: param!("description", Description, "Optional description for the index."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/vectorsdb/:databaseId/collections/:collectionId/indexes",
    namespace: "vectorsDB",
    name: "createVectorsDBIndex",
    sdk: "createIndex",
    scopes: &["vectorsdb.indexes.write"],
    event: Some("databases.[databaseId].tables.[tableId].indexes.[indexId].create"),
    audit: Some(Audit { event: "index.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..PRODUCT_LABELS },
    summary: "Create index",
    description: "/docs/references/vectorsdb/create-index.md",
    group: "indexes",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(202, "index")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, key, kind, columns, orders, lengths, description } = params;
    let new = New { key, kind, columns, orders, lengths, description };
    schema::indexes::create(context, Api::Vectors, &database_id, &collection_id, new).await
}
