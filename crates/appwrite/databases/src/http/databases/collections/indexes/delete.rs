use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::GROUPS;
use crate::LABELS;
use crate::http::database_fields::Field;
use appwrite_core::platform::params::SdkOptions;

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    param!("key", Field::ProjectIndexKey, "Index Key."),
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
    serve: Php,
);
