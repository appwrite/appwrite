use crate::http::tokens::*;

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/tokens/:tokenId",
    namespace: "tokens", name: "updateToken", sdk: "update",
    scopes: &["tokens.write"], groups: GROUPS, labels: WRITE,
    summary: "Update token",
    description: "Update a token by its unique ID. Use this endpoint to update a token's expiry date.",
    group: "tokens", auth: AUTH, params: Update, responses: &[ok!("resourceToken")],
    serve: Php,
);
