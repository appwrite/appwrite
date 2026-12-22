use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/prefs",
    namespace: "project",
    name: "getPrefs", sdk: "getPrefs",
    scopes: &["project.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get project preferences",
    description: "Get the project preferences. Preferences are a key-value object stored on the project for anyone working on it.",
    auth: &["Admin","Key"],
    params: Empty, responses: &[ok!("preferences")],
    serve: Php,
);
