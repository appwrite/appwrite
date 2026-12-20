use crate::http::tokens::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/tokens/buckets/:bucketId/files/:fileId",
    namespace: "tokens", name: "listFileTokens", sdk: "list",
    scopes: &["tokens.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List tokens",
    description: "List all the tokens created for a specific file or bucket. You can use the query params to filter your results.",
    group: "files", auth: AUTH, params: List, responses: &[ok!("resourceTokenList")],
    serve: Php,
);
