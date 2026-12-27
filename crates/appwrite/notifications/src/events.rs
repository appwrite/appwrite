//! Keeps a console user's open Console and devices in step with their notifications.
use appwrite_core::platform::ActionContext;
use serde_json::json;

use crate::model::Notification;

const UPDATE: &str = "users.[userId].notifications.[notificationId].update";

/// Tells each owner's realtime channels of their changed notifications, then their devices of the
/// alerts they read.
pub async fn updated(ctx: &ActionContext<'_>, notifications: &[Notification]) {
    broadcast(ctx, notifications).await;
    read(ctx, notifications).await;
}

pub(super) async fn broadcast(ctx: &ActionContext<'_>, notifications: &[Notification]) {
    for notification in notifications.iter().filter(|notification| notification.is_owned()) {
        let params = [
            ("userId".to_owned(), notification.resource_id.clone()),
            ("notificationId".to_owned(), notification.id.clone()),
        ];
        ctx.console_event(UPDATE, &params, &notification.resource_id, notification).await;
    }
}

/// Pushes each owner of a read alert once, with only data: it shows nothing and wakes the app,
/// which clears those alerts from the tray.
async fn read(ctx: &ActionContext<'_>, notifications: &[Notification]) {
    let mut owners: Vec<(&str, Vec<&str>)> = Vec::new();
    for notification in notifications.iter().filter(|item| item.is_owned() && item.is_read_alert()) {
        let (user, alert) = (notification.resource_id.as_str(), notification.subject_id.as_str());
        match owners.iter_mut().find(|(owner, _)| *owner == user) {
            Some((_, alerts)) if alerts.contains(&alert) => {}
            Some((_, alerts)) => alerts.push(alert),
            None => owners.push((user, vec![alert])),
        }
    }
    for (user, alerts) in owners {
        let recipients = json!([{"address": user, "channel": "push"}]);
        let push = json!({"data": {"type": "read", "alertIds": alerts.join(",")}});
        ctx.notify(recipients, push).await;
    }
}
