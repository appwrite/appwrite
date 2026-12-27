//! Request services for notifications: what other users, devices and the audit log are told.
use serde::Serialize;
use serde_json::{Value, json};

use super::ActionContext;

impl ActionContext<'_> {
    /// Tells a console user's realtime connections of the event, now, with `payload`.
    pub async fn console_event<T: Serialize>(
        &self,
        event: &str,
        params: &[(String, String)],
        user_id: &str,
        payload: &T,
    ) {
        self.0.console_event(event, params, user_id, payload).await;
    }

    /// Queues a message of the notifications worker. Every field it leaves out is PHP's default.
    pub async fn notify(&self, recipients: Value, push: Value) {
        let config = self.config();
        let message = json!({
            "project": null,
            "recipient": "",
            "recipients": recipients,
            "channels": [],
            "template": "",
            "templateParams": [],
            "deduplicationKey": "",
            "permissions": [],
            "name": "",
            "subject": "",
            "bodyTemplate": "",
            "body": "",
            "preview": "",
            "variables": [],
            "attachment": [],
            "events": [],
            "platform": config.platform,
            "headers": [],
            "push": push,
            "thread": [],
            "type": null,
        });
        self.0.enqueue(&config.queue_notifications, &message).await;
    }

    /// Queues an audit that is not the route's own, about `project`'s resource and by `actor`.
    pub async fn audit(&self, event: &str, resource: &str, project: &Value, actor: &Value) {
        if self.config().edition == "self-hosted" {
            return;
        }
        let message = json!({
            "project": project,
            "user": actor,
            "impersonatorUser": crate::event::empty_user(),
            "resource": resource,
            "mode": "default",
            "ip": self.client_ip(),
            "userAgent": self.user_agent(""),
            "event": event,
            "hostname": self.hostname(),
            "sdk": "",
            "sdkVersion": "",
            "reason": "",
        });
        self.0.enqueue(&self.config().queue_audits, &message).await;
    }
}
