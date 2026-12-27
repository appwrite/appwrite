use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/project",
    namespace: "project", aliases: &["/v1/projects/:projectId"],
    name: "deleteProject", sdk: "delete",
    scopes: &["project.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete project",
    description: "Delete a project.",
    auth: &["Admin","Key"], content_type: "",
    params: Empty, responses: &[(204, "none")],
    serve: Php,
);
