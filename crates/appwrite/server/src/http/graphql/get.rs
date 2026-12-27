use crate::http::graphql::*;

params! { spec Params {
    param!("query", Query::Text, "The query to execute."),
    param!("operationName", Text(256, ""), "The name of the operation to execute."),
    param!("variables", Text(0, ""), "The JSON encoded variables to use in the query."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/graphql",
    namespace: "graphql", name: "get", sdk: "get",
    scopes: &["graphql"], groups: GROUPS, labels: LABELS,
    summary: "GraphQL endpoint",
    description: "/docs/references/graphql/get.md",
    group: "graphql", auth: &["Admin", "Key", "Session", "JWT"],
    preview_only: true,
    params: Params, responses: &[(200, "any")],
    serve: Php,
);
