use crate::http::projects::*;

params! { spec Params {
    param!("projectId", Uid, "Project unique ID."),
    param!("teamId", Uid, "Team ID of the team to transfer project to."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/projects/:projectId/team",
    namespace: "projects", name: "updateProjectTeam", sdk: "updateTeam",
    scopes: &["projects.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project team",
    description: "/docs/references/projects/update-team.md",
    group: "projects", auth: &["Admin"],
    params: Params, responses: &[(200, "project")],
    serve: Php,
);
