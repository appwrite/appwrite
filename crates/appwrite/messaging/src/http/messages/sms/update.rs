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
    param!("content", Update(Message::Text(64230, 1)), "Email Content."),
    param!("draft", Update(Message::Flag), "Is message a draft"),
    param!("scheduledAt", Update(Message::ScheduledAt), "Scheduled delivery time for message in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. DateTime value must be in future."),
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
    serve: Php
);
