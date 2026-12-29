use appwrite_core::platform::params::{ProjectUid, RequiredText};
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_http::Method;

use crate::event::event_id;
use crate::http::issues::{GROUPS, find};
use crate::store::Store;

params! { Params {
    id: param!("issueId", ProjectUid, "Issue ID."),
    event: param!("eventId", RequiredText(36), "Event ID: 32 hex characters or a UUID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/errors/issues/:issueId/events/:eventId",
    namespace: "errors", name: "getIssueEvent", sdk: "getIssueEvent",
    scopes: &["errors.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get issue event",
    description: "/docs/references/errors/get-issue-event.md",
    group: "issues", auth: &["Admin", "Key"],
    params: Params, responses: &[ok!("errorEvent")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id, event } = params;

    let missing = || Error::new(ErrorType::ErrorsEventNotFound);
    let event = event_id(&event).ok_or_else(missing)?;
    let db = ctx.db()?;
    let issue = find(&db, &id).await?;
    let project = ctx.project().sequence.clone();
    let event = Store::new(ctx.errors_clickhouse()?, &project).event(issue.id(), &event).await?.ok_or_else(missing)?;

    Ok(ctx.ok(&event))
}
