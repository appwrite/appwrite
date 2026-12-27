use super::{AUTH, GROUPS};
use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, QueryList, SelectableQueries, Text};
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

params! { Params {
    queries: param!("queries", SelectableQueries(QueryList(&collections::PROJECTS, "Projects"), collections::PROJECTS_SELECTABLE), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, teamId, labels, search, accessedAt"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/organization/projects",
    namespace: "organization", name: "listOrganizationProjects", sdk: "listProjects",
    scopes: &["projects.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List organization projects",
    description: "Get a list of all projects. You can use the query params to filter your results.",
    group: "projects", auth: AUTH, params: Params, responses: &[ok!("projectList")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    super::list(ctx, params.queries, &params.search, params.total).await
}
