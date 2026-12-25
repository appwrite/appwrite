use crate::http::project::*;

params! { spec Params {
    param!("labels", Field::Labels, "Array of project labels. Replaces the previous labels. Maximum of 1000 labels are allowed, each up to 36 alphanumeric characters long."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/labels",
    namespace: "project", aliases: &["/v1/projects/:projectId/labels"],
    name: "updateProjectLabels", sdk: "updateLabels",
    scopes: &["project.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project labels",
    description: "Update the project labels. Labels can be used to easily filter projects in an organization.",
    auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
