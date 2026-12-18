use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{Labels, Route};
use appwrite_core::{ok, param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", Uid, "Database ID."),
    param!("collectionId", Uid, "Collection ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/documentsdb/:databaseId/collections/:collectionId",
    namespace: "documentsDB",
    name: "getDocumentsDBCollection",
    sdk: "getCollection",
    scopes: &["documentsdb.collections.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Get collection",
    description: "/docs/references/documentsdb/get-collection.md",
    group: "collections",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("collection")],
    serve: Php,
);
