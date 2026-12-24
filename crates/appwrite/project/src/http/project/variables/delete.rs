use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/project/variables/:variableId",
    namespace: "project",
    name: "deleteProjectVariable", sdk: "deleteVariable",
    scopes: &["project.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete project variable",
    description: "Delete a variable by its unique ID. ",
    group: "variables", auth: &["Admin","Key"], content_type: "",
    params: GetVariableParams, responses: &[(204, "none")],
    serve: Php,
);
