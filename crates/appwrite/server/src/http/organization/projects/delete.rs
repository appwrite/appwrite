use crate::http::organization::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/organization/projects/:projectId",
    namespace: "organization", name: "deleteOrganizationProject", sdk: "deleteProject",
    scopes: &["projects.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete organization project",
    description: "Delete a project by its unique ID.",
    group: "projects", auth: AUTH, content_type: "", params: Project, responses: &[(204, "none")],
    serve: Php,
);
