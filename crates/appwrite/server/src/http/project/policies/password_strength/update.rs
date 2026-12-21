use crate::http::project::*;

params! { spec Params {
    param!("min", Field::PasswordLength, "Minimum password length. Value must be between 8 and 256. Default is 8."),
    param!("uppercase", Field::OptionalFlag, "Whether passwords must include at least one uppercase letter."),
    param!("lowercase", Field::OptionalFlag, "Whether passwords must include at least one lowercase letter."),
    param!("number", Field::OptionalFlag, "Whether passwords must include at least one number."),
    param!("symbols", Field::OptionalFlag, "Whether passwords must include at least one symbol."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/password-strength",
    namespace: "project",
    name: "updateProjectPasswordStrengthPolicy", sdk: "updatePasswordStrengthPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update password strength policy",
    description: "Update the password strength requirements for users in the project.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("policyPasswordStrength")],
    serve: Php,
);
