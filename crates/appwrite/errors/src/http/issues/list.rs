use appwrite_core::database::{LIMIT_COUNT, collections, documents};
use appwrite_core::platform::params::{Bool, QueryList, Text};
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_database::Query;
use utopia_http::Method;
use utopia_query::Method as Kind;

use super::GROUPS;
use crate::model::{ISSUES, Issue, IssueList};
use crate::store::Store;

/// The most issues an environment filter matches; the most recently seen are kept.
const ENVIRONMENT_ISSUES: usize = 5000;

params! { Params {
    queries: param!("queries", QueryList(&collections::ERROR_ISSUES, "ErrorIssues"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). You may filter on the following attributes: status, substatus, level, platform, assigneeId, resourceType, resourceId, firstRelease, lastRelease, firstSeen, lastSeen, count, userCount, search"),
    environment: param!("environment", Text(64, ""), "Only issues with events in this environment, such as `production`. Matches the 5,000 issues most recently seen there."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/errors/issues",
    namespace: "errors", name: "listIssues", sdk: "listIssues",
    scopes: &["errors.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List issues",
    description: "/docs/references/errors/list-issues.md",
    group: "issues", auth: &["Admin", "Key"],
    params: Params, responses: &[ok!("errorIssueList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { mut queries, environment, total } = params;

    let db = ctx.db()?;
    queries.resolve_cursor::<Issue>(&db, ISSUES, "Issue", |_| true).await?;
    let mut queries = queries.into_inner();
    // `environments` has no index: the rollup names the issues seen there.
    if !environment.is_empty() {
        let project = ctx.project().sequence.clone();
        let ids = Store::new(ctx.errors_clickhouse()?, &project).issues_in(&environment, ENVIRONMENT_ISSUES).await?;
        if ids.is_empty() {
            return Ok(ctx.ok(&IssueList { total: 0, issues: Vec::new() }));
        }
        queries.push(Query::equal("$id", ids));
    }
    if !queries.iter().any(|query| matches!(query.method(), Kind::OrderAsc | Kind::OrderDesc | Kind::OrderRandom)) {
        queries.push(Query::order_desc("lastSeen", None));
    }

    let filters = Query::group_by_type(&queries)?.filters;
    let issues = documents::find(&db, ISSUES, queries).await?;
    let total = if total { db.count(ISSUES, filters, Some(LIMIT_COUNT)).await? } else { 0 };

    Ok(ctx.ok(&IssueList { total, issues }))
}
