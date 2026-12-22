use crate::http::presences::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/presences/:presenceId",
    namespace: "presences", name: "deletePresence", sdk: "delete",
    scopes: &["presences.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete presence",
    description: "/docs/references/presences/delete.md",
    group: "presences", auth: &["Admin", "Key", "Session", "JWT"], content_type: "",
    params: ById, responses: &[(204, "none")],
    serve: Php,
);
