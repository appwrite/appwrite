use crate::http::console::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/console/scopes/project",
    namespace: "console", name: "listConsoleProjectScopes", sdk: "listProjectScopes",
    scopes: &["public"], groups: &[Group::Api], labels: Labels::NONE,
    summary: "List project scopes",
    description: "List all scopes available for project API keys, along with a description for each scope.",
    group: "console", auth: &["Admin"], params: ListScopes, responses: &[ok!("consoleKeyScopeList")],
    serve: Php,
);
