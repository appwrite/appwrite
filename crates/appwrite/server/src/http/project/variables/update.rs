use crate::http::project::*;

params! { spec Params {
    param!("variableId", Field::VariableId, "Variable unique ID."),
    param!("key", Field::UpdatedVariableKey, "Variable key. Letters, digits and underscores only, must not start with a digit. Max length: 255 chars."),
    param!("value", Field::UpdatedValue, "Variable value. Max length: 8192 chars."),
    param!("secret", Field::NullableFlag, "Secret variables can be updated or deleted, but only projects can read them during build and runtime."),
    param!("description", Field::UpdatedDescription, "Optional description for the variable."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/variables/:variableId",
    namespace: "project",
    name: "updateProjectVariable", sdk: "updateVariable",
    scopes: &["project.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project variable",
    description: "Update variable by its unique ID.",
    group: "variables", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("variable")],
    serve: Php,
);
