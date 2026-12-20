use crate::http::console::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/console/variables",
    namespace: "console", name: "getVariables", sdk: "variables",
    scopes: &["projects.read"], groups: &[Group::Api, Group::Projects], labels: Labels::NONE,
    summary: "Get variables", description: "Get all Environment Variables that are relevant for the console.",
    group: "console", auth: &["Admin"], params: Variables, responses: &[ok!("consoleVariables")],
    serve: Php,
);
