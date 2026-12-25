use crate::http::project::*;

params! { spec Params {
    param!("enabled", Field::OptionalFlag, "Enable password rotation. Disabled by default."),
    param!("maxAge", Field::Rotation, "Maximum password age in seconds. Minimum allowed value is 86400 seconds (1 day), and maximum is 10 years, which is 315360000 seconds. Defaults to 1 year, which is 31536000 seconds."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/password-rotation",
    namespace: "project",
    name: "updatePasswordRotationPolicy", sdk: "updatePasswordRotationPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update password rotation policy",
    description: "Require a password reset when an email/password sign-in uses a password older than the configured maximum age. Options left out keep their current value.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
