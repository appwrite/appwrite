use crate::http::notifications::*;

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/notifications",
    namespace: "notifications", name: "updateMany", sdk: "updateMany",
    scopes: &["account"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update notifications",
    description: "Mark the signed-in user's notifications that match the queries as read or unread, such as every notification about one alert, filtered by `subjectType` and `subjectId`, or every unread one. Without queries, every notification of the user changes. At most 100 notifications change per request, and the response lists them, so repeat the request while it returns 100.",
    auth: &["Admin"], params: UpdateMany, responses: &[ok!("notificationList")],
    serve: Php,
);
