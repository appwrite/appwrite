//! `GET /v1/functions`: `Modules/Functions/Http/Functions/XList.php`.

use crate::unported::Unported;
use appwrite_compute::model::{self, FUNCTION};
use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, QueryList, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::{GROUPS, LABELS, READ};

params! { Params {
    queries: param!("queries", QueryList(&collections::FUNCTIONS, "Functions"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, enabled, runtime, deploymentId, schedule, scheduleNext, schedulePrevious, timeout, entrypoint, commands, installationId"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/functions",
    namespace: "functions",
    name: "listFunctions",
    sdk: "list",
    scopes: READ,
    groups: GROUPS,
    labels: LABELS,
    summary: "List functions",
    description: "Get a list of all the project's functions. You can use the query params to filter your results.",
    group: "functions",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("functionList")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        mut queries,
        search,
        // A disabled total must skip the count query.
        total,
    } = params;

    if context.render().before(1, 4, 0) {
        return Err(context.refuse(Unported::ScheduleRuns));
    }
    let db = context.db()?;

    queries.search(&search);

    let list = context.observe_compute_list(&db);
    let (functions, total) =
        appwrite_compute::listing::page(context, &db, "functions", "Function", queries, total).await?;

    drop(list);
    model::render_list(context.render(), &FUNCTION, total, &functions, context.function_attributes(), &[])
}
