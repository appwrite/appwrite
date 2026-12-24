use crate::http::project::*;

params! { spec Params {
    param!("total", Field::SessionLimit, "Set the maximum number of sessions allowed per user. Value can be between 1 and 100."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/session-limit",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/max-sessions"],
    name: "updateProjectSessionLimitPolicy", sdk: "updateSessionLimitPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update session limit policy",
    description: "Update the maximum number of sessions allowed per user. When the limit is hit, the oldest session will be deleted to make room for new one.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
