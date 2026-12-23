use crate::http::project::*;

params! { spec Params {
    param!("totp", Field::OptionalFlag, "Set to true to allow TOTP to complete an MFA challenge, or false to disable it."),
    param!("email", Field::OptionalFlag, "Set to true to allow email to complete an MFA challenge, or false to disable it."),
    param!("phone", Field::OptionalFlag, "Set to true to allow phone (SMS) to complete an MFA challenge, or false to disable it."),
    param!("custom", Field::OptionalFlag, "Set to true to allow the custom factor to complete an MFA challenge, or false to disable it."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/mfa-factors",
    namespace: "project",
    name: "updateProjectMFAFactorsPolicy", sdk: "updateMFAFactorsPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update MFA factors policy",
    description: "Updating this policy allows you to control which factors users can use to complete an MFA challenge. Disabled factors cannot be used to create a challenge and are reported as unavailable when listing factors. The custom factor is disabled by default; enable it to deliver challenge codes through your own channel. Recovery codes always remain available as a fallback.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
