use crate::http::project::*;

params! { spec Params {
    param!("enabled", Field::Disabled, "Set whether or not to block aliased emails during signup and email updates."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/deny-aliased-email",
    namespace: "project", aliases: &["/v1/project/policies/deny-canonical-email","/v1/project/auth/canonical-emails"],
    name: "updateProjectDenyAliasedEmailPolicy", sdk: "updateDenyAliasedEmailPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update deny aliased email policy",
    description: "Configures if aliased emails such as subaddresses and emails with suffixes are denied during new users sign-ups and email updates.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
