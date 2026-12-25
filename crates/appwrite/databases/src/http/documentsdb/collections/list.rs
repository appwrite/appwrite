use appwrite_core::platform::params::{Bool, Text, Uid};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::http::schema::{CatalogQueries, Resource};
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", Uid, "Database ID."),
    queries: param!("queries", CatalogQueries(Resource::Collection, Api::Documents), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, enabled, documentSecurity"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/documentsdb/:databaseId/collections",
    namespace: "documentsDB",
    name: "listDocumentsDBCollections",
    sdk: "listCollections",
    scopes: &["documentsdb.collections.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}", ..PRODUCT_LABELS },
    summary: "List collections",
    description: "/docs/references/documentsdb/list-collections.md",
    group: "collections",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("collectionList")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, mut queries, search, total } = params;

    queries.search(&search);

    queries.list(context, Some(&database_id), None, total).await
}
