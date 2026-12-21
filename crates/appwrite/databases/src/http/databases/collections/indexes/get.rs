//! `GET /v1/databases/:databaseId/collections/:collectionId/indexes/:key`.

use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::Api;
use crate::http::schema;
use crate::http::schema::IndexKey;
use crate::{GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    key: param!("key", IndexKey, "Index Key."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/databases/:databaseId/collections/:collectionId/indexes/:key",
    namespace: "databases",
    name: "getIndex",
    sdk: "getIndex",
    scopes: &["collections.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Get index",
    description: "/docs/references/databases/get-index.md",
    group: "indexes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[ok!("index")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.getIndex" },
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        collection_id,
        // Index keys use the project UID length limit.
        key,
    } = params;

    let db = context.db()?;

    schema::get_index(&db, Api::Collections, &database_id, &collection_id, &key).await
}
