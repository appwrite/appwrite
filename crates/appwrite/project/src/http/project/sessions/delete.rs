use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/project/sessions",
    namespace: "project",
    name: "deleteProjectSessions", sdk: "deleteSessions",
    scopes: &["users.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete all project sessions",
    description: "Delete all sessions in the project. Any session created before this request will be invalidated immediately: users will be signed out of every active client (web, mobile, server SDKs, JWTs), and will be able to sign in again afterwards. API keys are not affected by this action.",
    group: "sessions", auth: &["Admin","Key"], content_type: "",
    params: Empty, responses: &[(204, "none")],
    serve: Php,
);
