//! `GET /v1/databases/:databaseId/collections/:collectionId/attributes`.

use appwrite_core::platform::params::{Bool, ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::http::schema::{CatalogQueries, Resource};
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID."),
    queries: param!("queries", CatalogQueries(Resource::Attribute, Api::Collections), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: key, type, size, required, array, status, error"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/databases/:databaseId/collections/:collectionId/attributes",
    namespace: "databases",
    name: "listAttributes",
    sdk: "listAttributes",
    scopes: &["collections.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "List attributes",
    description: "/docs/references/databases/list-attributes.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[ok!("attributeList")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.listColumns" },
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        collection_id,
        queries,
        // A disabled total skips the catalog count.
        total,
    } = params;

    queries.list(context, Some(&database_id), Some(&collection_id), total).await
}
