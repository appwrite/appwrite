use appwrite_core::platform::Route;
use appwrite_core::platform::params::RequiredText;
use appwrite_core::{param, params};

use crate::MESSAGES_WRITE;
use crate::http::fields::Field;
use crate::http::messages::fields::{Create, Field as Message};

params! { spec Params {
    param!("messageId", Field::ProjectCustomId, "Message ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("subject", RequiredText(998), "Email Subject."),
    param!("content", RequiredText(64230), "Email Content."),
    param!("topics", Create(Message::Recipients), "List of Topic IDs."),
    param!("users", Create(Message::Recipients), "List of User IDs."),
    param!("targets", Create(Message::Recipients), "List of Targets IDs."),
    param!("cc", Create(Message::Recipients), "Array of target IDs to be added as CC."),
    param!("bcc", Create(Message::Recipients), "Array of target IDs to be added as BCC."),
    param!("attachments", Create(Message::Attachments), "Array of compound ID strings of bucket IDs and file IDs to be attached to the email. They should be formatted as <BUCKET_ID>:<FILE_ID>."),
    param!("draft", Create(Message::Flag), "Is message a draft"),
    param!("html", Create(Message::Flag), "Is content of type HTML"),
    param!("scheduledAt", Create(Message::ScheduledAt), "Scheduled delivery time for message in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. DateTime value must be in future."),
    param!("replyToEmail", Create(Message::ReplyTo), "Email address to reply to. If not set, defaults to the sender email address."),
    param!("replyToName", Create(Message::Text(128, 0)), "Name of the reply to recipient. If not set, defaults to the sender name."),
    param!("emails", Create(Message::Emails), "List of email addresses to send the message to. Use this to deliver to recipients that are not backed by an Appwrite user, target, or topic."),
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
    serve: Php
);
