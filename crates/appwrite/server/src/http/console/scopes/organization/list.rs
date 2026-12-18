use crate::http::console::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/console/scopes/organization",
    namespace: "console", name: "listConsoleOrganizationScopes", sdk: "listOrganizationScopes",
    scopes: &["public"], groups: &[Group::Api], labels: Labels::NONE,
    summary: "List organization scopes",
    description: "List all scopes available for organization API keys, along with a description for each scope.",
    group: "console", auth: &["Admin"], params: ListScopes, responses: &[ok!("consoleKeyScopeList")],
    serve: Php,
);
