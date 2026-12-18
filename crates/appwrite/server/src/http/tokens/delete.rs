use crate::http::tokens::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/tokens/:tokenId",
    namespace: "tokens", name: "deleteToken", sdk: "delete",
    scopes: &["tokens.write"], groups: GROUPS, labels: WRITE,
    summary: "Delete token", description: "Delete a token by its unique ID.",
    group: "tokens", auth: AUTH, params: ById, responses: &[(204, "none")],
    serve: Php,
);
