use appwrite_core::compute::Unavailable;
use appwrite_core::database::collections::FUNCTION_FRAMEWORKS;
use appwrite_core::platform::params::{Bool, StaticQueryList};
use appwrite_core::platform::{ActionContext, Group, Reply, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::Method;

use crate::LABELS;

params! { Params {
    queries: param!("queries", StaticQueryList(&FUNCTION_FRAMEWORKS, "FunctionFrameworks"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: key, name, runtimes"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/functions/frameworks",
    namespace: "functions",
    name: "listFunctionFrameworks",
    sdk: "listFrameworks",
    scopes: &["public"],
    groups: &[Group::Api],
    labels: LABELS,
    summary: "List frameworks",
    description: "List the web frameworks functions can run on this server, such as Express, with the runtimes each one supports.",
    group: "frameworks",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("functionFrameworkList")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { queries, total } = params;

    let Some(catalogs) = context.compute() else {
        return Err(context.refuse(Unavailable));
    };

    let list = catalogs.list_function_frameworks(queries, total).await?;

    Ok(context.ok(&list))
}
