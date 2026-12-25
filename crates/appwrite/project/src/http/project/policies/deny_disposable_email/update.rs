use crate::http::project::*;

params! { spec Params {
    param!("enabled", Field::Disabled, "Set whether or not to block disposable email addresses during signup and email updates."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/deny-disposable-email",
    namespace: "project", aliases: &["/v1/project/auth/disposable-emails"],
    name: "updateProjectDenyDisposableEmailPolicy", sdk: "updateDenyDisposableEmailPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update deny disposable email policy",
    description: "Configures if disposable emails from known temporary domains are denied during new users sign-ups and email updates.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
