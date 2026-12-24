//! `PATCH /v1/messaging/messages/email/:messageId`: `Modules/Messaging/Http/Messages/Email/Update.php`.

use utopia_database::Value;
use utopia_http::Response;

use appwrite_core::database::documents::strings;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::MESSAGES_WRITE;
use crate::http::messages::fields::{NewAttachments, NewEmails, NewFlag, NewIds, NewReplyTo, NewText, ScheduledAt};
use crate::http::messages::files;
use crate::http::messages::write::{Changes, Kind, Revision};

params! { Params {
    message_id: param!("messageId", ProjectUid, "Message ID."),
    topics: param!("topics", NewIds, "List of Topic IDs."),
    users: param!("users", NewIds, "List of User IDs."),
    targets: param!("targets", NewIds, "List of Targets IDs."),
    subject: param!("subject", NewText(998, 1), "Email Subject."),
    content: param!("content", NewText(64230, 1), "Email Content."),
    draft: param!("draft", NewFlag, "Is message a draft"),
    html: param!("html", NewFlag, "Is content of type HTML"),
    cc: param!("cc", NewIds, "Array of target IDs to be added as CC."),
    bcc: param!("bcc", NewIds, "Array of target IDs to be added as BCC."),
    scheduled_at: param!("scheduledAt", ScheduledAt, "Scheduled delivery time for message in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. DateTime value must be in future."),
    attachments: param!("attachments", NewAttachments, "Array of compound ID strings of bucket IDs and file IDs to be attached to the email. They should be formatted as <BUCKET_ID>:<FILE_ID>."),
    reply_to_email: param!("replyToEmail", NewReplyTo, "Email address to reply to. Pass an empty string to restore the provider or sender default."),
    reply_to_name: param!("replyToName", NewText(128, 0), "Name of the reply to recipient. Pass an empty string to restore the provider or sender default."),
    emails: param!("emails", NewEmails, "List of email addresses to send the message to. Use this to deliver to recipients that are not backed by an Appwrite user, target, or topic."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/messages/email/:messageId",
    name: "updateEmail",
    scopes: MESSAGES_WRITE,
    event: "messages.[messageId].update",
    audit: ("message.update", "message/{response.$id}"),
    resource: "messages",
    summary: "Update email",
    description: "/docs/references/messaging/update-email.md",
    group: "messages",
    params: Params,
    responses: &[ok!("message")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        message_id,
        topics,
        users,
        targets,
        subject,
        content,
        draft,
        html,
        cc,
        bcc,
        scheduled_at,
        attachments,
        reply_to_email,
        reply_to_name,
        emails,
    } = params;

    let db = context.db()?;
    let changes = Changes { topics, users, targets, draft, scheduled_at };
    let revision = Revision::load(
        context,
        &db,
        &message_id,
        Kind::Email,
        changes,
        attachments.as_deref(),
        emails.as_deref(),
    )
    .await?;

    let mut data = revision.data();
    let sent = [
        ("subject", subject.map(|text| Value::from(text.as_str()))),
        ("content", content.map(|text| Value::from(text.as_str()))),
        (
            "attachments",
            match attachments {
                Some(attachments) => Some(files::attachments(&db, Some(attachments)).await?),
                None => None,
            },
        ),
        ("html", html.map(Value::Bool)),
        ("cc", cc.map(|ids| strings(&ids))),
        ("bcc", bcc.map(|ids| strings(&ids))),
        ("emails", emails.map(|emails| strings(&emails))),
        ("replyToEmail", reply_to_email.map(|text| Value::from(text.as_str()))),
        ("replyToName", reply_to_name.map(|text| Value::from(text.as_str()))),
    ];
    for (key, value) in sent {
        if let Some(value) = value {
            data.set(key.into(), value);
        }
    }

    revision.save(context, &db, data).await
}
