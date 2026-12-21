use crate::http::organization::*;

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/organization/projects/:projectId",
    namespace: "organization", name: "updateOrganizationProject", sdk: "updateProject",
    scopes: &["projects.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update organization project",
    description: "Update a project by its unique ID.",
    group: "projects", auth: AUTH, params: UpdateProject, responses: &[ok!("project")],
    serve: Php,
);
