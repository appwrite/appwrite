use crate::http::project::*;

params! { spec Params {
    param!("total", Field::UserLimit, "Set the maximum number of users allowed in the project. Value can be between 0 and 10000. Use 0 or null to disable the limit."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/user-limit",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/limit"],
    name: "updateProjectUserLimitPolicy", sdk: "updateUserLimitPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update user limit policy",
    description: "Update the maximum number of users in the project. When the limit is hit or amount of existing users already exceeded the limit, all users remain active, but new user sign up will be prohibited.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
