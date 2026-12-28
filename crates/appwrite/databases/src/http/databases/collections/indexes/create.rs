use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};
use utopia_query::schema::IndexType;

use crate::http::database_fields::{Description, IndexColumns, IndexKind, IndexLengths, IndexOrders};
use crate::http::schema::indexes::New;
use crate::http::schema::{self, IndexKey};
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    key: param!("key", IndexKey, "Index Key."),
    kind: param!("type", IndexKind("DatabasesIndexType", &[IndexType::Key, IndexType::Fulltext, IndexType::Unique, IndexType::Spatial, IndexType::Trigram]), "Index type."),
    columns: param!("attributes", IndexColumns(r#"["username"]"#), "Array of attributes to index. Maximum of 100 attributes are allowed, each 32 characters long."),
    orders: param!("orders", IndexOrders, "Array of index orders. Maximum of 100 orders are allowed."),
    lengths: param!("lengths", IndexLengths, "Length of index. Maximum of 100"),
    description: param!("description", Description, "Optional description for the index."),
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
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, key, kind, columns, orders, lengths, description } = params;
    let new = New { key, kind, columns, orders, lengths, description };
    schema::indexes::create(context, Api::Collections, &database_id, &collection_id, new).await
}
