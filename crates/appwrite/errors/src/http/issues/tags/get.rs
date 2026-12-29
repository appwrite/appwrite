use appwrite_core::platform::params::{ProjectUid, RequiredText};
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

use crate::http::issues::{GROUPS, find};
use crate::model::TagValueList;
use crate::store::Store;

params! { Params {
    id: param!("issueId", ProjectUid, "Issue ID."),
    key: param!("key", RequiredText(32), "Tag key."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/errors/issues/:issueId/tags/:key",
    namespace: "errors", name: "getIssueTag", sdk: "getIssueTag",
    scopes: &["errors.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get issue tag",
    description: "/docs/references/errors/get-issue-tag.md",
    group: "issues", auth: &["Admin", "Key"],
    params: Params, responses: &[ok!("errorTagValueList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id, key } = params;

    let db = ctx.db()?;
    let issue = find(&db, &id).await?;
    let project = ctx.project().sequence.clone();
    let (values, total) = Store::new(ctx.errors_clickhouse()?, &project).tag(issue.id(), &key).await?;

    Ok(ctx.ok(&TagValueList { total, values }))
}
