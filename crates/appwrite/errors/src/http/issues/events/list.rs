use appwrite_core::platform::params::{Bool, LimitOffset, ProjectUid};
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

use crate::http::issues::{GROUPS, find};
use crate::model::EventList;
use crate::store::Store;

params! { Params {
    id: param!("issueId", ProjectUid, "Issue ID."),
    queries: param!("queries", LimitOffset, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Only supported methods are limit and offset"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/errors/issues/:issueId/events",
    namespace: "errors", name: "listIssueEvents", sdk: "listIssueEvents",
    scopes: &["errors.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List issue events",
    description: "/docs/references/errors/list-issue-events.md",
    group: "issues", auth: &["Admin", "Key"],
    params: Params, responses: &[ok!("errorEventList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id, queries, total } = params;

    let db = ctx.db()?;
    let issue = find(&db, &id).await?;
    let project = ctx.project().sequence.clone();
    let store = Store::new(ctx.errors_clickhouse()?, &project);
    let events = store.events(issue.id(), queries.limit().unwrap_or(25), queries.offset()).await?;
    let total = if total { store.count_events(issue.id()).await? } else { 0 };

    Ok(ctx.ok(&EventList { total, events }))
}
