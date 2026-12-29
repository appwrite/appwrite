use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

use super::{GROUPS, find};
use crate::model::Issue;

params! { Params {
    id: param!("issueId", ProjectUid, "Issue ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/errors/issues/:issueId",
    namespace: "errors", name: "getIssue", sdk: "getIssue",
    scopes: &["errors.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get issue",
    description: "/docs/references/errors/get-issue.md",
    group: "issues", auth: &["Admin", "Key"],
    params: Params, responses: &[ok!("errorIssue")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.db()?;
    let issue = find(&db, &params.id).await?;

    Ok(ctx.ok(&Issue::from(&issue)))
}
