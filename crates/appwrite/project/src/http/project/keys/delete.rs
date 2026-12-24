use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/project/keys/:keyId",
    namespace: "project", aliases: &["/v1/projects/:projectId/keys/:keyId"],
    name: "deleteProjectKey", sdk: "deleteKey",
    scopes: &["keys.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete project key",
    description: "Delete a key by its unique ID. Once deleted, the key can no longer be used to authenticate API calls.",
    group: "keys", auth: &["Admin","Key"], content_type: "",
    params: GetKeyParams, responses: &[(204, "none")],
    serve: Php,
);
