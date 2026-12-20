use crate::http::notifications::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/notifications",
    namespace: "notifications", name: "listNotifications", sdk: "list",
    scopes: &["account"], groups: GROUPS, labels: Labels::NONE,
    summary: "List notifications",
    description: "/docs/references/notifications/list-notifications.md",
    auth: &["Admin"], params: List, responses: &[ok!("notificationList")],
    serve: Php,
);
