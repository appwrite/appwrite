use appwrite_core::platform::Route;
use appwrite_core::platform::params::RequiredText;
use appwrite_core::{param, params};

use crate::MESSAGES_WRITE;
use crate::http::fields::Field;
use crate::http::messages::fields::{Create, Field as Message};

params! { spec Params {
    param!("messageId", Field::ProjectCustomId, "Message ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("content", RequiredText(64230), "SMS Content."),
    param!("topics", Create(Message::Recipients), "List of Topic IDs."),
    param!("users", Create(Message::Recipients), "List of User IDs."),
    param!("targets", Create(Message::Recipients), "List of Targets IDs."),
    param!("draft", Create(Message::Flag), "Is message a draft"),
    param!("scheduledAt", Create(Message::ScheduledAt), "Scheduled delivery time for message in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. DateTime value must be in future."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/messages/sms",
    name: "createSMS",
    scopes: MESSAGES_WRITE,
    event: "messages.[messageId].create",
    audit: ("message.create", "message/{response.$id}"),
    resource: "messages",
    summary: "Create SMS",
    description: "/docs/references/messaging/create-sms.md",
    group: "messages",
    params: Params,
    responses: &[(201, "message")],
    request_examples: serde_json::json!({
        "draft": {
            "summary": "Create an SMS draft without sending it",
            "value": {"messageId": "<MESSAGE_ID>", "content": "Welcome to our app.", "draft": true},
        },
    }),
    sdk_current: "createSMS",
    sdk_aliases: &[("createSms", "1.8.0")],
    serve: Php
);
