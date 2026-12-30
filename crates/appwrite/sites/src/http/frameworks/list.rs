//! `GET /v1/sites/frameworks`: `Modules/Sites/Http/Frameworks/XList.php`.

use appwrite_compute::inputs::MissingCatalog;
use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, StaticQueryList};
use appwrite_core::platform::{ActionContext, Group, Reply, Route};
use appwrite_core::{Result, ok, params, sites};
use utopia_http::Method;

use crate::LABELS;

params! { Params {
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    queries: param!("queries", StaticQueryList(&collections::SITE_FRAMEWORKS, "SiteFrameworks"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: key, name, buildRuntime, runtimes"),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/sites/frameworks",
    namespace: "sites",
    name: "listFrameworks",
    sdk: "listFrameworks",
    scopes: &["public"],
    groups: &[Group::Api],
    labels: LABELS,
    summary: "List frameworks",
    description: "Get a list of all frameworks that are currently available on the server instance.",
    group: "frameworks",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("frameworkList")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { total, queries } = params;

    let Some(catalog) = context.site_frameworks() else {
        return Err(context.refuse(MissingCatalog));
    };
    let enabled = &context.config().sites_runtimes;
    let list = sites::list_frameworks(catalog, enabled, context.runtime_stages(), queries, total).await?;

    Ok(context.ok(&list))
}
