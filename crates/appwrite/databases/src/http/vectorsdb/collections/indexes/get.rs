use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{Labels, Route};
use appwrite_core::{ok, param, params};
use utopia_http::Method;

use crate::http::database_fields::Field;
use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", Uid, "Database ID."),
    param!("collectionId", Uid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    param!("key", Field::IndexKey, "Index Key."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/vectorsdb/:databaseId/collections/:collectionId/indexes/:key",
    namespace: "vectorsDB",
    name: "getVectorsDBIndex",
    sdk: "getIndex",
    scopes: &["vectorsdb.indexes.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Get index",
    description: "/docs/references/vectorsdb/get-index.md",
    group: "indexes",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("index")],
    serve: Php,
);
