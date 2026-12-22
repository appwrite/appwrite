use crate::http::project::*;

params! { spec Params {
    param!("enabled", Field::Disabled, "Set whether or not to restrict sign-ups and email updates to corporate email addresses only."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/deny-corporate-email",
    namespace: "project", aliases: &["/v1/project/auth/corporate-emails"],
    name: "updateProjectDenyCorporateEmailPolicy", sdk: "updateDenyCorporateEmailPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update deny non-corporate email policy",
    description: "Configures if only corporate email addresses (non-free and non-disposable domains) are allowed during new user sign-ups and email updates.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
