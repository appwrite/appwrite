use crate::http::organization::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/organization/projects/:projectId/keys",
    namespace: "organization", name: "listProjectKeys", sdk: "listProjectKeys",
    scopes: &["organization.projects.keys.read", "keys.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List project keys",
    description: "Get a list of all API keys of a project in your organization.",
    group: "keys", auth: AUTH, params: ListKeys, responses: &[ok!("keyList")],
    serve: Php,
);
