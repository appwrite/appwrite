use crate::http::organization::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/organization/projects/:projectId/keys/:keyId",
    namespace: "organization", name: "deleteProjectKey", sdk: "deleteProjectKey",
    scopes: &["organization.projects.keys.write", "keys.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete project key",
    description: "Delete a project key by its unique ID. Once deleted, the key can no longer be used to authenticate API calls.",
    group: "keys", auth: AUTH, content_type: "", params: Key, responses: &[(204, "none")],
    serve: Php,
);
