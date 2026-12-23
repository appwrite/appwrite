use crate::http::organization::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/organization/projects",
    namespace: "organization", name: "listOrganizationProjects", sdk: "listProjects",
    scopes: &["projects.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List organization projects",
    description: "Get a list of all projects. You can use the query params to filter your results.",
    group: "projects", auth: AUTH, params: ListProjects, responses: &[ok!("projectList")],
    serve: Php,
);
