use crate::http::project::inputs::Enabled;
use crate::http::project::stored;
use crate::http::project::*;
use crate::model::Project;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    enabled: param!("enabled", Enabled, "Toggle session alert policy. Set to true if you want users to receive email notifications when a sessions are created for their users, or false to not send email alerts."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/session-alert",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/session-alerts"],
    name: "updateProjectSessionAlertPolicy", sdk: "updateSessionAlertPolicy",
    scopes: &["policies.write","project.policies.write"],
    event: Some("projects.[projectId].policies.[policy].update"),
    audit: Some(Audit { event: "projects.[projectId].policies.[policy].update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update session alert policy",
    description: "Updating this policy allows you to control if email alert is sent upon session creation. When enabled, and user signs into their account, they will be sent an email notification. There is an exception, the first session after a new sign up does not trigger an alert, even if the policy is enabled.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let project = stored::change_policy(ctx, "session-alert", |auths| {
        auths.set("sessionAlerts".into(), params.enabled.into());
    })
    .await?;

    Ok(ctx.ok(&Project::new(&project, ctx.switches(), ctx.render())))
}
