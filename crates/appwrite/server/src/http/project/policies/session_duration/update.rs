use crate::http::project::*;

params! { spec Params {
    param!("duration", Field::SessionDuration, "Maximum session length in seconds. Minium allowed value is 60 seconds, and maximum is 1 year, which is 31536000 seconds."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/session-duration",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/duration"],
    name: "updateProjectSessionDurationPolicy", sdk: "updateSessionDurationPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update session duration policy",
    description: "Update maximum duration how long sessions created within a project should stay active for.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
