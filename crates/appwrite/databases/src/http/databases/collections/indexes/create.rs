use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::params::SdkOptions;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;
use utopia_query::schema::IndexType;

use crate::http::database_fields::Field;
use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    param!("key", Field::IndexCreateKey, "Index Key."),
    param!("type", Field::IndexType("DatabasesIndexType", &[IndexType::Key, IndexType::Fulltext, IndexType::Unique, IndexType::Spatial, IndexType::Trigram]), "Index type."),
    param!("attributes", Field::IndexAttributes { project: true, example: r#"["username"]"# }, "Array of attributes to index. Maximum of 100 attributes are allowed, each 32 characters long."),
    param!("orders", Field::IndexOrders, "Array of index orders. Maximum of 100 orders are allowed."),
    param!("lengths", Field::IndexLengths, "Length of index. Maximum of 100"),
    param!("description", Field::Description, "Optional description for the index."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases/:databaseId/collections/:collectionId/indexes",
    namespace: "databases",
    name: "createIndex",
    sdk: "createIndex",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].indexes.[indexId].create"),
    audit: Some(Audit { event: "index.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Create index",
    description: "/docs/references/databases/create-index.md",
    group: "indexes",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(202, "index")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.createIndex" },
    serve: Php,
);
