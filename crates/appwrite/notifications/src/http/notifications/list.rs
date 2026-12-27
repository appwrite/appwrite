use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::{LIMIT_COUNT, documents};

use crate::http::notifications::*;

params! { Params {
    queries: param!("queries", QueryList(&collections::NOTIFICATIONS, "Notifications"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: read, type, channel, messageId, projectId, resourceType, resourceId, parentResourceType, parentResourceId, firstSeen, lastSeen, subjectType, subjectId, status"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/notifications",
    namespace: "notifications", name: "listNotifications", sdk: "list",
    scopes: &["account"], groups: GROUPS, labels: Labels::NONE,
    summary: "List notifications",
    description: "/docs/references/notifications/list-notifications.md",
    auth: &["Admin"], params: Params, responses: &[ok!("notificationList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { queries, total } = params;

    let user = owner(ctx)?;
    let db = ctx.platform_db()?;
    let mut queries = queries.into_inner();

    // The same inbox resolves the cursor, the page and the count.
    if let Some(id) = cursor_id(&queries)? {
        let lookup = inbox(&user).into_iter().chain([Query::equal("$id", [id.as_str()])]).collect();
        let cursor = db.find_one(NOTIFICATIONS, lookup).await?;
        if cursor.is_empty() {
            return Err(Error::with_message(
                ErrorType::GeneralCursorNotFound,
                format!("Notification '{id}' for the 'cursor' value not found."),
            ));
        }
        set_cursor(&mut queries, cursor);
    }
    queries.extend(inbox(&user));

    let filters = Query::group_by_type(&queries)?.filters;
    let notifications = documents::find(&db, NOTIFICATIONS, queries).await?;
    let total = if total { db.count(NOTIFICATIONS, filters, Some(LIMIT_COUNT)).await? } else { 0 };

    Ok(ctx.ok(&NotificationList { total, notifications }))
}
