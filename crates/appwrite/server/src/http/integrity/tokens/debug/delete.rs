use crate::http::integrity::*;

params! { spec Params {
    param!("debugTokenId", PlatformUid, "Debug token ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/integrity/tokens/debug/:debugTokenId",
    namespace: "integrity", name: "deleteDebugToken", sdk: "deleteDebugToken",
    scopes: &["keys.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete debug token",
    description: "Delete a debug token. Requests that send it stop passing the integrity check right away.",
    group: "tokens", auth: SERVER_AUTH, content_type: "", params: Params, responses: &[(204, "none")],
    serve: Php,
);
