use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};
use utopia_query::schema::IndexType;

use crate::http::database_fields::{Description, IndexColumns, IndexKind, IndexLengths, IndexOrders};
use crate::http::schema::indexes::New;
use crate::http::schema::{self, IndexKey};
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    key: param!("key", IndexKey, "Index Key."),
    kind: param!("type", IndexKind("DocumentsDBIndexType", &[IndexType::Key, IndexType::Fulltext, IndexType::Unique]), "Index type."),
    columns: param!("attributes", IndexColumns(r#"["username"]"#), "Array of attributes to index. Maximum of 100 attributes are allowed, each 32 characters long."),
    orders: param!("orders", IndexOrders, "Array of index orders. Maximum of 100 orders are allowed."),
    lengths: param!("lengths", IndexLengths, "Length of index. Maximum of 100"),
    description: param!("description", Description, "Optional description for the index."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/documentsdb/:databaseId/collections/:collectionId/indexes",
    namespace: "documentsDB",
    name: "createDocumentsDBIndex",
    sdk: "createIndex",
    scopes: &["documentsdb.indexes.write"],
    event: Some("databases.[databaseId].collections.[collectionId].indexes.[indexId].create"),
    audit: Some(Audit { event: "index.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..PRODUCT_LABELS },
    summary: "Create index",
    description: "/docs/references/documentsdb/create-index.md",
    group: "indexes",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(202, "index")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, key, kind, columns, orders, lengths, description } = params;
    let new = New { key, kind, columns, orders, lengths, description };
    schema::indexes::create(context, Api::Documents, &database_id, &collection_id, new).await
}
