use crate::http::organization::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/organization/projects",
    namespace: "organization", name: "createOrganizationProject", sdk: "createProject",
    scopes: &["projects.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create organization project",
    description: "Create a new project.",
    group: "projects", auth: AUTH, params: CreateProject, responses: &[(201, "project")],
    serve: Php,
);
