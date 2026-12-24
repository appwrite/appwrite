//! `DELETE /v1/messaging/messages/:messageId`: `Modules/Messaging/Http/Messages/Delete.php`.

use utopia_http::Response;

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result, params};

use crate::MESSAGES_WRITE;
use crate::http::messages::write::{Status, is_past};
use crate::model::Message;

params! { Params {
    message_id: param!("messageId", ProjectUid, "Message ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/messaging/messages/:messageId",
    name: "delete",
    scopes: MESSAGES_WRITE,
    event: "messages.[messageId].delete",
    audit: ("message.delete", "message/{request.messageId}"),
    resource: "messages",
    summary: "Delete message",
    description: "/docs/references/messaging/delete-message.md",
    group: "messages",
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let message = db.get_document("messages", &params.message_id, Vec::new(), false).await?;
    if message.is_empty() {
        return Err(Error::new(ErrorType::MessageNotFound));
    }
    // A message being processed can be deleted: a worker that stops while sending leaves it there.
    let scheduled = Status::of(&message) == Some(Status::Scheduled);
    if scheduled && message.string("scheduledAt").is_none_or(|date| is_past(&date)) {
        return Err(Error::new(ErrorType::MessageAlreadyScheduled));
    }

    context.commit();
    if let Some(schedule_id) = message.string("scheduleId").filter(|id| scheduled && !id.is_empty()) {
        // A schedule without its message sends nothing.
        if let Err(error) = context.platform_db()?.delete_document("schedules", &schedule_id).await {
            tracing::warn!(error = %error, "Message schedule not deleted");
        }
    }
    db.delete_document("messages", message.id()).await?;
    context.event_param("messageId", message.id());
    context.event_payload(&Message::from(&message).stored()?);

    Ok(context.no_content())
}
