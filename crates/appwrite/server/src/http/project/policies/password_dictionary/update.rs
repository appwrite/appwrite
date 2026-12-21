use crate::http::project::*;

params! { spec Params {
    param!("enabled", Field::Enabled, "Toggle password dictionary policy. Set to true if you want password change to block passwords in the dictionary, or false to allow them. When changing this policy, existing passwords remain valid."),
    param!("denyList", Field::DenyList, "Custom blocked values using case-sensitive equality. Up to 100 entries of 1 to 256 characters. Omit or pass null to preserve, an array to replace, or [] to clear. Combined authentication settings must fit within 16,384 characters."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/password-dictionary",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/password-dictionary"],
    name: "updateProjectPasswordDictionaryPolicy", sdk: "updatePasswordDictionaryPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update password dictionary policy",
    description: "Updating this policy allows you to control if new passwords are checked against most common passwords dictionary. When enabled, and user changes their password, password must not be contained in the dictionary.\n\nCustom denyList entries use case-sensitive equality and apply only while this policy is enabled. Omit denyList or pass null to preserve it, pass an array to replace it, or pass [] to clear it. Entries are stored without trimming or deduplication. Existing passwords remain valid for sign-in and password confirmation. The combined serialized project authentication configuration must fit within 16,384 characters, even when each list meets its entry limits.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
