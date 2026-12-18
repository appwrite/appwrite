use crate::http::notifications::*;

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/notifications/:notificationId",
    namespace: "notifications", name: "updateNotification", sdk: "update",
    scopes: &["account"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update notification",
    description: "/docs/references/notifications/update-notification.md",
    auth: &["Admin"], params: Update, responses: &[ok!("notification")],
    serve: Php,
);
