use crate::http::graphql::*;

params! { spec Params {
    param!("query", Query::Body(r#"{"query":"mutation { accountUpdateName(name: \"Walter\") { name } }"}"#), "The query or queries to execute."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/graphql/mutation",
    namespace: "graphql", name: "createMutation", sdk: "mutation",
    scopes: &["graphql"], groups: GROUPS, labels: LABELS,
    summary: "GraphQL endpoint",
    description: "/docs/references/graphql/post.md",
    group: "graphql", auth: &["Admin", "Key", "Session", "JWT"], method_type: "graphql",
    params: Params, responses: &[(200, "any")],
    serve: Php,
);
