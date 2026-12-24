use crate::http::project::*;

params! { spec Params {
    param!("enabled", Field::Enabled, "Set to true to allow account devices, or false to disable them for this project."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/account-devices",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/account-devices"],
    name: "updateProjectAccountDevicesPolicy", sdk: "updateAccountDevicesPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update account devices policy",
    description: "Update whether account devices are enabled for the project. When enabled, a browser can create an account device that holds multiple sessions and switch between them. When disabled, account devices can no longer be created, so each browser is limited to a single active session.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
