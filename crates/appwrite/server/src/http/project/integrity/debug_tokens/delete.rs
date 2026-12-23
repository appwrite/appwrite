use crate::http::project::*;

params! { spec Params {
    param!("debugTokenId", Field::PlatformId, "Debug token ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/project/integrity/debug-tokens/:debugTokenId",
    namespace: "project",
    name: "deleteIntegrityDebugToken", sdk: "deleteIntegrityDebugToken",
    scopes: &["keys.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete integrity debug token",
    description: "Delete a debug token. Apps using it can no longer get new integrity tokens with it; integrity tokens it already gave out last until they expire.",
    group: "integrity", auth: &["Admin","Key"], content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Php,
);
