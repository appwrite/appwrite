use crate::http::project::*;

params! { spec Params {
    param!("enabled", Field::Enabled, "Toggle password personal data policy. Set to true if you want to block passwords including user's personal data, or false to allow it. When changing this policy, existing passwords remain valid."),
    param!("denyList", Field::DenyList, "Custom blocked values using case-insensitive substring matching. Up to 100 entries of 1 to 256 characters. Omit or pass null to preserve, an array to replace, or [] to clear. Combined authentication settings must fit within 16,384 characters."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/password-personal-data",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/personal-data"],
    name: "updateProjectPasswordPersonalDataPolicy", sdk: "updatePasswordPersonalDataPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update password personal data policy",
    description: "Updating this policy allows you to control if password strength is checked against personal data. When enabled, and user sets or changes their password, the password must not contain user ID, name, email or phone number.\n\nCustom denyList entries use case-insensitive substring matching and apply only while this policy is enabled. Omit denyList or pass null to preserve it, pass an array to replace it, or pass [] to clear it. Entries are stored without trimming or deduplication. Existing passwords remain valid for sign-in and password confirmation. The combined serialized project authentication configuration must fit within 16,384 characters, even when each list meets its entry limits.\nPassword recovery also checks the recovered user profile, closing the previous gap in profile-based personal-data validation.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
