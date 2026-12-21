use crate::http::projects::*;

params! { spec Params {
    param!("projectId", Uid, "Project unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/projects/:projectId/stages",
    namespace: "projects", name: "listStages", sdk: "listStages",
    scopes: &["stages.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List stages",
    description: "/docs/references/projects/list-stages.md",
    group: "stages", auth: &["Admin"],
    params: Params, responses: &[(200, "stageList")],
    serve: Php,
);
