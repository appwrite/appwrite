use crate::http::organization::*;

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/organization/projects/:projectId/keys/:keyId",
    namespace: "organization", name: "updateProjectKey", sdk: "updateProjectKey",
    scopes: &["organization.projects.keys.write", "keys.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project key",
    description: "Update a project key by its unique ID. Use this endpoint to update the name, scopes, or expiration time of an API key.",
    group: "keys", auth: AUTH, params: UpdateKey, responses: &[ok!("key")],
    serve: Php,
);
