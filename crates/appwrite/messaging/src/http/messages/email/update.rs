use appwrite_core::platform::Route;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::{ok, param, params};

use crate::MESSAGES_WRITE;
use crate::http::messages::fields::{Field as Message, Update};

params! { spec Params {
    param!("messageId", ProjectUid, "Message ID."),
    param!("topics", Update(Message::Recipients), "List of Topic IDs."),
    param!("users", Update(Message::Recipients), "List of User IDs."),
    param!("targets", Update(Message::Recipients), "List of Targets IDs."),
    param!("subject", Update(Message::Text(998, 1)), "Email Subject."),
    param!("content", Update(Message::Text(64230, 1)), "Email Content."),
    param!("draft", Update(Message::Flag), "Is message a draft"),
    param!("html", Update(Message::Flag), "Is content of type HTML"),
    param!("cc", Update(Message::Recipients), "Array of target IDs to be added as CC."),
    param!("bcc", Update(Message::Recipients), "Array of target IDs to be added as BCC."),
    param!("scheduledAt", Update(Message::ScheduledAt), "Scheduled delivery time for message in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. DateTime value must be in future."),
    param!("attachments", Update(Message::Attachments), "Array of compound ID strings of bucket IDs and file IDs to be attached to the email. They should be formatted as <BUCKET_ID>:<FILE_ID>."),
    param!("replyToEmail", Update(Message::ReplyTo), "Email address to reply to. Pass an empty string to restore the provider or sender default."),
    param!("replyToName", Update(Message::Text(128, 0)), "Name of the reply to recipient. Pass an empty string to restore the provider or sender default."),
    param!("emails", Update(Message::Emails), "List of email addresses to send the message to. Use this to deliver to recipients that are not backed by an Appwrite user, target, or topic."),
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
    serve: Php
);
