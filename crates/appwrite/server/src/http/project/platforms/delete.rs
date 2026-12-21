use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/project/platforms/:platformId",
    namespace: "project", aliases: &["/v1/projects/:projectId/platforms/:platformId"],
    name: "deleteProjectPlatform", sdk: "deletePlatform",
    scopes: &["platforms.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete project platform",
    description: "Delete a platform by its unique ID. This endpoint removes the platform and all its configurations from the project.",
    group: "platforms", auth: &["Admin","Key"], content_type: "",
    params: GetPlatformParams, responses: &[(204, "none")],
    serve: Php,
);
