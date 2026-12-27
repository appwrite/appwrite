use crate::http::notifications::*;

params! { Params {
    id: param!("notificationId", Uid, "Notification ID."),
    read: param!("read", Read, "Notification read status."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/notifications/:notificationId",
    namespace: "notifications", name: "updateNotification", sdk: "update",
    scopes: &["account"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update notification",
    description: "/docs/references/notifications/update-notification.md",
    auth: &["Admin"], params: Params, responses: &[ok!("notification")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id, read } = params;

    if !ctx.project().is_console() {
        return Err(Error::new(ErrorType::UserUnauthorized));
    }

    let db = ctx.platform_db()?;
    let notification = db.get_document(NOTIFICATIONS, &id, Vec::new(), false).await?;
    if notification.is_empty() {
        let hidden = db.authorization().skip(db.get_document(NOTIFICATIONS, &id, Vec::new(), false)).await?;
        let kind = if hidden.is_empty() { ErrorType::DocumentNotFound } else { ErrorType::UserUnauthorized };
        return Err(Error::new(kind));
    }

    let updated = [mark(&db, &notification, read).await?];
    events::updated(ctx, &updated).await;

    let [notification] = updated;
    Ok(ctx.ok(&notification))
}
