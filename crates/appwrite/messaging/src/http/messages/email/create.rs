//! `POST /v1/messaging/messages/email`: `Modules/Messaging/Http/Messages/Email/Create.php`.

use utopia_database::Value;
use utopia_database::value::Array;
use utopia_http::Response;

use appwrite_core::database::documents::strings;
use appwrite_core::platform::params::{ProjectCustomId, RequiredText};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, params};

use crate::MESSAGES_WRITE;
use crate::http::messages::fields::{Attachments, Emails, Flag, Ids, ReplyTo, ScheduledAt, Text};
use crate::http::messages::files;
use crate::http::messages::write::{Kind, NewMessage, Recipients};

params! { Params {
    message_id: param!("messageId", ProjectCustomId, "Message ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    subject: param!("subject", RequiredText(998), "Email Subject."),
    content: param!("content", RequiredText(64230), "Email Content."),
    topics: param!("topics", Ids, "List of Topic IDs."),
    users: param!("users", Ids, "List of User IDs."),
    targets: param!("targets", Ids, "List of Targets IDs."),
    cc: param!("cc", Ids, "Array of target IDs to be added as CC."),
    bcc: param!("bcc", Ids, "Array of target IDs to be added as BCC."),
    attachments: param!("attachments", Attachments, "Array of compound ID strings of bucket IDs and file IDs to be attached to the email. They should be formatted as <BUCKET_ID>:<FILE_ID>."),
    draft: param!("draft", Flag, "Is message a draft"),
    html: param!("html", Flag, "Is content of type HTML"),
    scheduled_at: param!("scheduledAt", ScheduledAt, "Scheduled delivery time for message in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. DateTime value must be in future."),
    reply_to_email: param!("replyToEmail", ReplyTo, "Email address to reply to. If not set, defaults to the sender email address."),
    reply_to_name: param!("replyToName", Text(128, 0), "Name of the reply to recipient. If not set, defaults to the sender name."),
    emails: param!("emails", Emails, "List of email addresses to send the message to. Use this to deliver to recipients that are not backed by an Appwrite user, target, or topic."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/messages/email",
    name: "createEmail",
    scopes: MESSAGES_WRITE,
    event: "messages.[messageId].create",
    audit: ("message.create", "message/{response.$id}"),
    resource: "messages",
    summary: "Create email",
    description: "/docs/references/messaging/create-email.md",
    group: "messages",
    params: Params,
    responses: &[(201, "message")],
    request_examples: serde_json::json!({
        "draft": {
            "summary": "Create an email draft without sending it",
            "value": {"messageId": "<MESSAGE_ID>", "subject": "Welcome", "content": "Welcome to our app.", "draft": true},
        },
    }),
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        message_id,
        subject,
        content,
        topics,
        users,
        targets,
        cc,
        bcc,
        attachments,
        draft,
        html,
        scheduled_at,
        reply_to_email,
        reply_to_name,
        emails,
    } = params;

    let db = context.db()?;
    let recipients = Recipients { topics, users, targets: targets.clone() };
    let message =
        NewMessage::new(message_id, Kind::Email, recipients, !emails.is_empty(), draft, scheduled_at)?;
    message.check_targets(&db, [targets, cc.clone(), bcc.clone()].concat()).await?;
    if attachments.as_ref().is_some_and(|files| !files.is_empty()) {
        files::authorize(context, "Attachments require the files.read scope.")?;
    }

    let mut data = Array::new();
    data.set("subject".into(), Value::from(subject.as_str()));
    data.set("content".into(), Value::from(content.as_str()));
    data.set("html".into(), Value::Bool(html));
    data.set("cc".into(), strings(&cc));
    data.set("bcc".into(), strings(&bcc));
    data.set("attachments".into(), files::attachments(&db, attachments).await?);
    data.set("emails".into(), strings(&emails));
    data.set("replyToEmail".into(), Value::from(reply_to_email.as_str()));
    data.set("replyToName".into(), Value::from(reply_to_name.as_str()));

    message.create(context, &db, data).await
}
