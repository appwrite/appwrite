use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/keys/:keyId",
    namespace: "project", aliases: &["/v1/projects/:projectId/keys/:keyId"],
    name: "getProjectKey", sdk: "getKey",
    scopes: &["keys.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get project key",
    description: "Get a key by its unique ID. ",
    group: "keys", auth: &["Admin","Key"],
    params: GetKeyParams, responses: &[ok!("key")],
    serve: Php,
);
