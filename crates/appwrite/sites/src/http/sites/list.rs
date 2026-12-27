//! `GET /v1/sites`: `Modules/Sites/Http/Sites/XList.php`.

use appwrite_compute::model::{self, SITE};
use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, QueryList, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::{GROUPS, LABELS, READ};

params! { Params {
    queries: param!("queries", QueryList(&collections::SITES, "Sites"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, enabled, framework, deploymentId, buildCommand, installCommand, outputDirectory, installationId"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/sites",
    namespace: "sites",
    name: "listSites",
    sdk: "list",
    scopes: READ,
    groups: GROUPS,
    labels: LABELS,
    summary: "List sites",
    description: "Get a list of all the project's sites. You can use the query params to filter your results.",
    group: "sites",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("siteList")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        mut queries,
        search,
        // A disabled total must skip the count query.
        total,
    } = params;

    let db = context.db()?;

    queries.search(&search);

    let (sites, total) = appwrite_compute::listing::page(context, &db, "sites", "Site", queries, total).await?;

    model::render_list(context.render(), &SITE, total, &sites, context.site_attributes(), &[])
}
