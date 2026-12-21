use crate::http::project::*;

params! { spec Params {
    param!("variableId", Field::NewVariableId, "Variable unique ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("key", Field::VariableKey, "Variable key. Letters, digits and underscores only, must not start with a digit. Max length: 255 chars."),
    param!("value", Field::VariableValue, "Variable value. Max length: 8192 chars."),
    param!("secret", Field::Secret, "Secret variables can be updated or deleted, but only projects can read them during build and runtime."),
    param!("description", Field::Description, "Optional description for the variable."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/variables",
    namespace: "project",
    name: "createProjectVariable", sdk: "createVariable",
    scopes: &["project.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create project variable",
    description: "Create a new project environment variable. These variables can be accessed by all functions and sites in the project.",
    group: "variables", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "variable")],
    serve: Php,
);
