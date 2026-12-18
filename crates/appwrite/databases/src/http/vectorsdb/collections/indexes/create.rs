use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;
use utopia_query::schema::IndexType;

use crate::http::database_fields::Field;
use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", Uid, "Database ID."),
    param!("collectionId", Uid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    param!("key", Field::IndexKey, "Index Key."),
    param!("type", Field::IndexType("VectorsDBIndexType", &[IndexType::HnswEuclidean, IndexType::HnswDot, IndexType::HnswCosine, IndexType::Object, IndexType::Key, IndexType::Unique]), "Index type."),
    param!("attributes", Field::IndexAttributes { project: false, example: r#"["embeddings"]"# }, "Array of attributes to index. Maximum of 100 attributes are allowed, each 32 characters long."),
    param!("orders", Field::IndexOrders, "Array of index orders. Maximum of 100 orders are allowed."),
    param!("lengths", Field::IndexLengths, "Length of index. Maximum of 100"),
    param!("description", Field::Description, "Optional description for the index."),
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
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Create index",
    description: "/docs/references/vectorsdb/create-index.md",
    group: "indexes",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(202, "index")],
    serve: Php,
);
