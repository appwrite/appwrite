use crate::http::presences::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/presences/:presenceId",
    namespace: "presences", name: "getPresence", sdk: "get",
    scopes: &["presences.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get presence",
    description: "/docs/references/presences/get.md",
    group: "presences", auth: &["Admin", "Key", "Session", "JWT"],
    params: ById, responses: &[ok!("presence")],
    serve: Php,
);
