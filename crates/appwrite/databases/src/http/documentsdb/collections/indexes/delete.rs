use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::GROUPS;
use crate::LABELS;
use crate::http::database_fields::Field;

params! { spec Params {
    param!("databaseId", Uid, "Database ID."),
    param!("collectionId", Uid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    param!("key", Field::KeyWithEmptyDefault, "Index Key."),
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
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Delete index",
    description: "/docs/references/documentsdb/delete-index.md",
    group: "indexes",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Php,
);
