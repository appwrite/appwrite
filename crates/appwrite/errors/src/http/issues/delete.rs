use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Result, params, route};
use utopia_http::Method;

use super::{GROUPS, find};
use crate::model::{ISSUES, Issue};

params! { Params {
    id: param!("issueId", ProjectUid, "Issue ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/errors/issues/:issueId",
    namespace: "errors", name: "deleteIssue", sdk: "deleteIssue",
    scopes: &["errors.write"],
    event: Some("issues.[issueId].delete"),
    audit: Some(Audit { event: "issue.delete", resource: "issue/{request.issueId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Delete issue",
    description: "/docs/references/errors/delete-issue.md",
    group: "issues", auth: &["Admin", "Key"], content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.db()?;
    let issue = find(&db, &params.id).await?;
    // Its events stay in ClickHouse until their retention ends; a new event opens a new issue.
    db.delete_document(ISSUES, issue.id()).await?;

    ctx.event_param("issueId", issue.id());
    ctx.event_payload(&Issue::from(&issue));

    Ok(ctx.no_content())
}
