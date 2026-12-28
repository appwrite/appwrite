use crate::http::organization::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/organization/projects/:projectId/keys/:keyId",
    namespace: "organization", name: "getProjectKey", sdk: "getProjectKey",
    scopes: &["organization.projects.keys.read", "keys.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get project key",
    description: "Get a project key by its unique ID.",
    group: "keys", auth: AUTH, params: Key, responses: &[ok!("key")],
    serve: Php,
);
