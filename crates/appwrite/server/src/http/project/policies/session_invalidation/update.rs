use crate::http::project::*;

params! { spec Params {
    param!("enabled", Field::Enabled, "Toggle session invalidation policy. Set to true if you want password change to invalidate all sessions of an user, or false to keep sessions active."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/session-invalidation",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/session-invalidation"],
    name: "updateProjectSessionInvalidationPolicy", sdk: "updateSessionInvalidationPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update session invalidation policy",
    description: "Updating this policy allows you to control if existing sessions should be invalidated when a password of a user is changed. When enabled, and user changes their password, they will be logged out of all their devices.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
