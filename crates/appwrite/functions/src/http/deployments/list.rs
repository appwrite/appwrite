//! `GET /v1/functions/:functionId/deployments`: `Modules/Functions/Http/Deployments/XList.php`.

use utopia_http::{Method, Response};

use appwrite_compute::model::{self, DEPLOYMENT};
use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, ProjectUid, QueryList, SelectableQueries, Text};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};

use crate::{GROUPS, LABELS, READ};

params! { Params {
    function_id: param!("functionId", ProjectUid, "Function ID."),
    queries: param!("queries", SelectableQueries(QueryList(&collections::DEPLOYMENTS, "Deployments"), collections::DEPLOYMENTS_SELECTABLE), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: buildSize, sourceSize, totalSize, buildDuration, status, activate, type"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/functions/:functionId/deployments",
    namespace: "functions",
    name: "listDeployments",
    sdk: "listDeployments",
    scopes: READ,
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "List deployments",
    description: "Get a list of all the function's code deployments. You can use the query params to filter your results.",
    group: "deployments",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("deploymentList")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        function_id,
        mut queries,
        search,
        // Skip the count when only the page is requested.
        total,
    } = params;

    let db = context.db()?;
    let function = crate::http::find_function(&db, &function_id).await?;

    queries.search(&search);

    let (deployments, total, selected) =
        appwrite_compute::deployments::list(&db, &function, "functions", queries, total).await?;

    model::render_list(context.render(), &DEPLOYMENT, total, &deployments, &[], &selected)
}
