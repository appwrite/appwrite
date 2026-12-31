use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use serde_json::Value;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/project/sessions",
    namespace: "project",
    name: "deleteProjectSessions", sdk: "deleteSessions",
    scopes: &["users.write"],
    event: Some("projects.[projectId].sessions.delete"),
    audit: Some(Audit { event: "project.sessions.delete", resource: "project/{project.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Delete all project sessions",
    description: "Delete all sessions in the project. Any session created before this request will be invalidated immediately: users will be signed out of every active client (web, mobile, server SDKs, JWTs), and will be able to sign in again afterwards. API keys are not affected by this action.",
    group: "sessions", auth: &["Admin","Key"], content_type: "",
    params: Empty, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, _: Empty) -> Result<Reply> {
    let (project, invalidated_at) = stored::invalidate(ctx, "sessionsInvalidatedAt").await?;
    let mut cleanup = appwrite_core::event::delete_message(&ctx.project().message_payload(), "sessions", Value::Null);
    cleanup["datetime"] = invalidated_at.into();
    ctx.enqueue_required(&ctx.config().queue_deletes, &cleanup).await?;
    ctx.event_param("projectId", project.id());
    Ok(ctx.no_content())
}
