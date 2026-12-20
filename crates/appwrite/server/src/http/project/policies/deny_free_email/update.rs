use crate::http::project::*;

params! { spec Params {
    param!("enabled", Field::Disabled, "Set whether or not to block free email addresses during signup and email updates."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/deny-free-email",
    namespace: "project", aliases: &["/v1/project/auth/free-emails"],
    name: "updateProjectDenyFreeEmailPolicy", sdk: "updateDenyFreeEmailPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update deny free email policy",
    description: "Configures if emails from free providers such as Gmail or Yahoo are denied during new users sign-ups and email updates.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
