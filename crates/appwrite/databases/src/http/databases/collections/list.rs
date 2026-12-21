//! `GET /v1/databases/:databaseId/collections`.

use appwrite_core::platform::params::{Bool, ProjectUid, SdkOptions, Text};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::http::schema::{CatalogQueries, Resource};
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    queries: param!("queries", CatalogQueries(Resource::Collection, Api::Collections), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, enabled, documentSecurity"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/databases/:databaseId/collections",
    namespace: "databases",
    name: "listCollections",
    sdk: "listCollections",
    scopes: &["collections.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}", ..LABELS },
    summary: "List collections",
    description: "/docs/references/databases/list-collections.md",
    group: "collections",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[ok!("collectionList")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.listTables" },
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        mut queries,
        search,
        // A disabled total skips the catalog count.
        total,
    } = params;

    queries.search(&search);

    queries.list(context, Some(&database_id), None, total).await
}
