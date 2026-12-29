use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_database::datetime::now;
use utopia_database::{Document, Value};
use utopia_http::Method;

use super::{GROUPS, find};
use crate::http::inputs::{NewChoice, NewCount, NewDate, NewText};
use crate::issue::{IGNORED, RESOLVED, STATUSES};
use crate::model::{ISSUES, Issue};

params! { Params {
    id: param!("issueId", ProjectUid, "Issue ID."),
    status: param!("status", NewChoice(STATUSES, "ErrorIssueStatus"), "Issue status. A resolved issue reopens on a new event, an ignored one once `ignoreUntil` passes or `ignoreCount` more events arrive, and a muted one never."),
    resolved_in: param!("resolvedInRelease", NewText(128), "Release the issue is resolved in, with `status` resolved: only events of this release or a later one reopen it."),
    ignore_until: param!("ignoreUntil", NewDate, "When an ignored issue reopens, in ISO 8601 format, with `status` ignored."),
    ignore_count: param!("ignoreCount", NewCount(1_000_000_000), "How many more events reopen an ignored issue, with `status` ignored."),
    assignee: param!("assigneeId", NewText(36), "ID of the team member the issue is assigned to. Empty unassigns it."),
    notes: param!("notes", NewText(2048), "Notes on the issue."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/errors/issues/:issueId",
    namespace: "errors", name: "updateIssue", sdk: "updateIssue",
    scopes: &["errors.write"],
    event: Some("issues.[issueId].update"),
    audit: Some(Audit { event: "issue.update", resource: "issue/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update issue",
    description: "/docs/references/errors/update-issue.md",
    group: "issues", auth: &["Admin", "Key"],
    params: Params, responses: &[ok!("errorIssue")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id, status, resolved_in, ignore_until, ignore_count, assignee, notes } = params;

    let resolving = status.as_deref() == Some(RESOLVED);
    let ignoring = status.as_deref() == Some(IGNORED);
    if resolved_in.is_some() && !resolving {
        return Err(invalid("`resolvedInRelease` is set only with `status` resolved."));
    }
    if (ignore_until.is_some() || ignore_count.is_some()) && !ignoring {
        return Err(invalid("`ignoreUntil` and `ignoreCount` are set only with `status` ignored."));
    }

    let db = ctx.db()?;
    let issue = find(&db, &id).await?;

    let mut changes = Document::default();
    if let Some(status) = &status {
        changes.put("status", status.as_str().into());
        // Each status keeps only its own conditions, so the worker never reads a stale one.
        changes.put("resolvedAt", if resolving { now().as_str().into() } else { Value::Null });
        changes.put("resolvedInRelease", resolved_in.unwrap_or_default().as_str().into());
        changes.put("ignoreUntil", ignore_until.map_or(Value::Null, |at| at.as_str().into()));
        // Stored as the count it reopens at.
        let reopens_at = ignore_count.map(|more| Issue::from(&issue).count.saturating_add(more));
        changes.put("ignoreCount", reopens_at.map_or(Value::Null, Value::Int));
    }
    if let Some(assignee) = assignee {
        changes.put("assigneeId", assignee.as_str().into());
    }
    if let Some(notes) = notes {
        changes.put("notes", notes.as_str().into());
    }

    let issue = if changes.is_empty() { issue } else { db.update_document(ISSUES, &id, changes).await? };
    ctx.event_param("issueId", issue.id());

    Ok(ctx.ok(&Issue::from(&issue)))
}

fn invalid(message: &'static str) -> Error {
    Error::with_message(ErrorType::GeneralArgumentInvalid, message)
}
