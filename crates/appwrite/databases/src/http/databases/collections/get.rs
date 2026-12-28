//! `GET /v1/databases/:databaseId/collections/:collectionId`.

use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::http::schema;
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/databases/:databaseId/collections/:collectionId",
    namespace: "databases",
    name: "getCollection",
    sdk: "getCollection",
    scopes: &["collections.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Get collection",
    description: "/docs/references/databases/get-collection.md",
    group: "collections",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[
        ok!("collection"),
    ],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.getTable" },
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        // Both APIs look up the parent in the project catalog.
        collection_id,
    } = params;

    let db = context.db()?;

    schema::get_collection(context, &db, Api::Collections, &database_id, &collection_id).await
}
