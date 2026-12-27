use appwrite_core::platform::params::{Bool, Text};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::http::schema::{self, CatalogQueries, Resource};
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    queries: param!("queries", CatalogQueries(Resource::Database, Api::Documents), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following columns: name"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/documentsdb",
    namespace: "documentsDB",
    name: "listDocumentsDBDatabases",
    sdk: "list",
    scopes: &["documentsdb.read"],
    groups: GROUPS,
    labels: Labels { before_auth: Some(schema::database_route), ..PRODUCT_LABELS },
    summary: "List databases",
    description: "/docs/references/documentsdb/list.md",
    group: "documentsdb",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("databaseList")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { mut queries, search, total } = params;

    queries.search(&search);

    queries.list(context, None, None, total).await
}
