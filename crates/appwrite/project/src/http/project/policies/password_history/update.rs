use crate::http::project::*;

params! { spec Params {
    param!("total", Field::History, "Set the password history length per user. Value can be between 1 and 20, or null to disable the limit."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/password-history",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/password-history"],
    name: "updateProjectPasswordHistoryPolicy", sdk: "updatePasswordHistoryPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update password history policy",
    description: "Updates one of password strength policies. Based on total length configured, previous password hashes are stored, and users cannot choose a new password that is already stored in the passwird history list, when updating an user password, or setting new one through password recovery.\n\nKeep in mind, while password history policy is disabled, the history is not being stored. Enabling the policy will not have any history on existing users, and it will only start to collect and enforce the policy on password changes since the policy is enabled.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
