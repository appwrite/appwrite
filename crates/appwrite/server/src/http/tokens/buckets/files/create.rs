use crate::http::tokens::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/tokens/buckets/:bucketId/files/:fileId",
    namespace: "tokens", name: "createFileToken", sdk: "createFileToken",
    scopes: &["tokens.write"], groups: &[Group::Api, Group::Token], labels: WRITE,
    summary: "Create file token",
    description: "Create a new token. A token is linked to a file. Token can be passed as a request URL search parameter.",
    group: "files", auth: AUTH, params: Create, responses: &[(201, "resourceToken")],
    serve: Php,
);
