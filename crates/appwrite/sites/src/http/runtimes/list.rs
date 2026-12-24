use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, StaticQueryList};
use appwrite_core::platform::{ActionContext, Group, Reply, Route};
use appwrite_core::{Result, ok, params, runtimes};
use utopia_http::Method;

use crate::LABELS;

params! { Params {
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    queries: param!("queries", StaticQueryList(&collections::RUNTIMES, "FunctionRuntimes"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: key, name, version, base, image, logo, supports, stage"),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/sites/runtimes",
    namespace: "sites",
    name: "listRuntimes",
    sdk: "listRuntimes",
    scopes: &["public"],
    groups: &[Group::Api],
    labels: LABELS,
    summary: "List runtimes",
    description: "Get a list of all build runtimes that are currently active for sites on your instance, with each version's lifecycle stage.",
    group: "runtimes",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("runtimeList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { total, queries } = params;

    let list = runtimes::list(&ctx.config().sites_runtimes, ctx.runtime_stages(), queries, total).await?;

    Ok(ctx.ok(&list))
}
