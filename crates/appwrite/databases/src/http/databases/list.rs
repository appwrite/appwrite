//! `GET /v1/databases`.

use appwrite_core::platform::params::{Bool, SdkOptions, Text};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::http::schema::{self, CatalogQueries, Resource};
use crate::{Api, GROUPS, LABELS};

params! { Params {
    queries: param!("queries", CatalogQueries(Resource::Database, Api::Collections), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/databases",
    namespace: "databases",
    name: "listDatabases",
    sdk: "list",
    scopes: &["databases.read"],
    groups: GROUPS,
    labels: Labels { before_auth: Some(schema::database_route), ..LABELS },
    summary: "List databases",
    description: "/docs/references/databases/list.md",
    group: "databases",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[ok!("databaseList")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.list" },
    sdk_aliases: &[],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        mut queries,
        search,
        // A disabled total skips the catalog count.
        total,
    } = params;

    queries.search(&search);

    queries.list(context, None, None, total).await
}
