use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/variables/:variableId",
    namespace: "project",
    name: "getProjectVariable", sdk: "getVariable",
    scopes: &["project.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get project variable",
    description: "Get a variable by its unique ID. ",
    group: "variables", auth: &["Admin","Key"],
    params: GetVariableParams, responses: &[ok!("variable")],
    serve: Php,
);
