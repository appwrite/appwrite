use crate::http::graphql::*;

params! { spec Params {
    param!("query", Query::Body(r#"{"query":"query { localeGet { ip } }"}"#), "The query or queries to execute."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/graphql",
    namespace: "graphql", name: "create", sdk: "query",
    scopes: &["graphql"], groups: GROUPS, labels: LABELS,
    summary: "GraphQL endpoint",
    description: "/docs/references/graphql/post.md",
    group: "graphql", auth: &["Admin", "Key", "Session", "JWT"], method_type: "graphql",
    params: Params, responses: &[(200, "any")],
    serve: Php,
);
