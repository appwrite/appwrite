use crate::http::projects::*;

params! { spec Params {
    param!("projectId", Uid, "Project unique ID."),
    param!("stageId", RequiredText(128), "SDK method key (namespace.method)."),
    param!("skip", Field::Flag(true), "Mark the stage as skipped."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/projects/:projectId/stages/:stageId",
    namespace: "projects", name: "updateStage", sdk: "updateStage",
    scopes: &["stages.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update stage",
    description: "/docs/references/projects/update-stage.md",
    group: "stages", auth: &["Admin"],
    params: Params, responses: &[(200, "stage")],
    serve: Php,
);
