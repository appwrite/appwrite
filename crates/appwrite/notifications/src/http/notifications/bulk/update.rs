use utopia_database::PermissionType;

use crate::http::notifications::*;

/// Notifications changed per request. A caller with more asks again until fewer come back.
const LIMIT: i64 = 100;

params! { Params {
    read: param!("read", Read, "Notification read status."),
    queries: param!("queries", QueryList(&collections::NOTIFICATIONS, "Notifications"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: read, type, channel, messageId, projectId, resourceType, resourceId, parentResourceType, parentResourceId, firstSeen, lastSeen, subjectType, subjectId, status"),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/notifications",
    namespace: "notifications", name: "updateMany", sdk: "updateMany",
    scopes: &["account"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update notifications",
    description: "Mark the signed-in user's notifications that match the queries as read or unread, such as every notification about one alert, filtered by `subjectType` and `subjectId`, or every unread one. Without queries, every notification of the user changes. At most 100 notifications change per request, and the response lists them, so repeat the request while it returns 100.",
    auth: &["Admin"], params: Params, responses: &[ok!("notificationList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { read, queries } = params;

    let user = owner(ctx)?;
    let db = ctx.platform_db()?;

    // Only the user's own inbox, and only the notifications that change.
    let mut queries = Query::group_by_type(&queries.into_inner())?.filters;
    queries.extend(inbox(&user));
    queries.push(Query::equal("read", [!read]));
    queries.push(Query::limit(LIMIT));
    let found = db.find(NOTIFICATIONS, queries, PermissionType::Read).await?;

    // One at a time, so each keeps its own last change and its place in the inbox.
    let mut notifications = Vec::with_capacity(found.len());
    for notification in &found {
        notifications.push(mark(&db, notification, read).await?);
    }
    events::updated(ctx, &notifications).await;

    Ok(ctx.ok(&NotificationList { total: notifications.len() as i64, notifications }))
}
