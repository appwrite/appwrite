use crate::http::organization::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/organization/projects/:projectId",
    namespace: "organization", name: "getOrganizationProject", sdk: "getProject",
    scopes: &["projects.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get organization project",
    description: "Get a project.",
    group: "projects", auth: AUTH, content_type: "", params: Project, responses: &[ok!("project")],
    serve: Php,
);
