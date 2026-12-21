use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project",
    namespace: "project", aliases: &["/v1/projects/:projectId"],
    name: "getProject", sdk: "get",
    scopes: &["project.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get project",
    description: "Get a project.",
    auth: &["Admin","Key"], content_type: "",
    params: Empty, responses: &[ok!("project")],
    serve: Php,
);
