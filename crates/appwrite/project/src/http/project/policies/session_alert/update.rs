use crate::http::project::*;

params! { spec Params {
    param!("enabled", Field::Enabled, "Toggle session alert policy. Set to true if you want users to receive email notifications when a sessions are created for their users, or false to not send email alerts."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/session-alert",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/session-alerts"],
    name: "updateProjectSessionAlertPolicy", sdk: "updateSessionAlertPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update session alert policy",
    description: "Updating this policy allows you to control if email alert is sent upon session creation. When enabled, and user signs into their account, they will be sent an email notification. There is an exception, the first session after a new sign up does not trigger an alert, even if the policy is enabled.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
