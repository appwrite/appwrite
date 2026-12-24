//! `PATCH /v1/messaging/messages/sms/:messageId`: `Modules/Messaging/Http/Messages/Sms/Update.php`.

use utopia_database::Value;
use utopia_http::Response;

use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::MESSAGES_WRITE;
use crate::http::messages::fields::{NewFlag, NewIds, NewText, ScheduledAt};
use crate::http::messages::write::{Changes, Kind, Revision};

params! { Params {
    message_id: param!("messageId", ProjectUid, "Message ID."),
    topics: param!("topics", NewIds, "List of Topic IDs."),
    users: param!("users", NewIds, "List of User IDs."),
    targets: param!("targets", NewIds, "List of Targets IDs."),
    content: param!("content", NewText(64230, 1), "Email Content."),
    draft: param!("draft", NewFlag, "Is message a draft"),
    scheduled_at: param!("scheduledAt", ScheduledAt, "Scheduled delivery time for message in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. DateTime value must be in future."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/messages/sms/:messageId",
    name: "updateSMS",
    scopes: MESSAGES_WRITE,
    event: "messages.[messageId].update",
    audit: ("message.update", "message/{response.$id}"),
    resource: "messages",
    summary: "Update SMS",
    description: "/docs/references/messaging/update-sms.md",
    group: "messages",
    params: Params,
    responses: &[ok!("message")],
    sdk_current: "updateSMS",
    sdk_aliases: &[("updateSms", "1.8.0")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        message_id,
        topics,
        users,
        targets,
        content,
        draft,
        scheduled_at,
    } = params;

    let db = context.db()?;
    let changes = Changes { topics, users, targets, draft, scheduled_at };
    let revision = Revision::load(context, &db, &message_id, Kind::Sms, changes, None, None).await?;

    let mut data = revision.data();
    if let Some(content) = content {
        data.set("content".into(), Value::from(content.as_str()));
    }

    revision.save(context, &db, data).await
}
