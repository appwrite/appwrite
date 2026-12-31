use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/project/passwords",
    namespace: "project",
    name: "deleteProjectPasswords", sdk: "deletePasswords",
    scopes: &["users.write"],
    event: Some("projects.[projectId].passwords.delete"),
    audit: Some(Audit { event: "project.passwords.delete", resource: "project/{project.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Delete all project passwords",
    description: "Delete all passwords in the project, forcing every user to reset their password. Any password set before this request stops working for email and password sign-in immediately: signing in returns a `user_password_reset_required` error until the user sets a new password through password recovery, or until a new password is set for them with the Users API. Existing sessions are not affected; call the delete sessions endpoint to sign users out as well. Users without a password and API keys are not affected by this action.",
    group: "passwords", auth: &["Admin","Key"], content_type: "",
    params: Empty, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, _: Empty) -> Result<Reply> {
    let (project, _) = stored::invalidate(ctx, "passwordsInvalidatedAt").await?;
    ctx.event_param("projectId", project.id());
    Ok(ctx.no_content())
}
