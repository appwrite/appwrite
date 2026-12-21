use crate::http::project::*;

params! { spec Params {
    param!("prefs", Field::Prefs, "Prefs key-value JSON object."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/prefs",
    namespace: "project",
    name: "updatePrefs", sdk: "updatePrefs",
    scopes: &["project.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project preferences",
    description: "Update the project preferences. The object you pass is stored as is and replaces any previous value. The maximum allowed prefs size is 64kB and throws an error if exceeded.",
    auth: &["Admin","Key"],
    params: Params, responses: &[ok!("preferences")],
    serve: Php,
);
