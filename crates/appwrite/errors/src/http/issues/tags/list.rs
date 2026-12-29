use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

use crate::http::issues::{GROUPS, find};
use crate::model::TagList;
use crate::store::Store;

params! { Params {
    id: param!("issueId", ProjectUid, "Issue ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/errors/issues/:issueId/tags",
    namespace: "errors", name: "listIssueTags", sdk: "listIssueTags",
    scopes: &["errors.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List issue tags",
    description: "/docs/references/errors/list-issue-tags.md",
    group: "issues", auth: &["Admin", "Key"],
    params: Params, responses: &[ok!("errorTagList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.db()?;
    let issue = find(&db, &params.id).await?;
    let project = ctx.project().sequence.clone();
    let (tags, total) = Store::new(ctx.errors_clickhouse()?, &project).tags(issue.id()).await?;

    Ok(ctx.ok(&TagList { total, tags }))
}
