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
    param!("title", Update(Message::Text(256, 1)), "Title for push notification."),
    param!("body", Update(Message::Text(64230, 1)), "Body for push notification."),
    param!("data", Update(Message::Data), "Additional Data for push notification."),
    param!("action", Update(Message::Text(256, 1)), "Action for push notification."),
    param!("image", Update(Message::Image), "Image for push notification. Must be a compound bucket ID to file ID of a jpeg, png, or bmp image in Appwrite Storage. It should be formatted as <BUCKET_ID>:<FILE_ID>."),
    param!("icon", Update(Message::Text(256, 1)), "Icon for push notification. Available only for Android and Web platforms."),
    param!("sound", Update(Message::Text(256, 1)), "Sound for push notification. Available only for Android and iOS platforms."),
    param!("color", Update(Message::Text(256, 1)), "Color for push notification. Available only for Android platforms."),
    param!("tag", Update(Message::Text(256, 1)), "Tag for push notification. Available only for Android platforms."),
    param!("badge", Update(Message::Badge), "Badge for push notification. Available only for iOS platforms."),
    param!("draft", Update(Message::Flag), "Is message a draft"),
    param!("scheduledAt", Update(Message::ScheduledAt), "Scheduled delivery time for message in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. DateTime value must be in future."),
    param!("contentAvailable", Update(Message::Flag), "If set to true, the notification will be delivered in the background. Available only for iOS Platform."),
    param!("critical", Update(Message::Flag), "If set to true, the notification will be marked as critical. This requires the app to have the critical notification entitlement. Available only for iOS Platform."),
    param!("priority", Update(Message::Priority), "Set the notification priority. \"normal\" will consider device battery state and may send notifications later. \"high\" will always attempt to immediately deliver the notification."),
    param!("channelId", Update(Message::Text(256, 0)), "ID of the notification channel to deliver the notification on. The app must have already created a channel with this ID, otherwise the channel from the app manifest is used. Pass an empty string to clear it. Available only for Android platforms."),
    param!("mutableContent", Update(Message::Flag), "If set to true, iOS runs the app's notification service extension before showing the notification, so it can change the content. Pushes with an image always set it. Available only for iOS Platform."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/messages/push/:messageId",
    name: "updatePush",
    scopes: MESSAGES_WRITE,
    event: "messages.[messageId].update",
    audit: ("message.update", "message/{response.$id}"),
    resource: "messages",
    summary: "Update push notification",
    description: "/docs/references/messaging/update-push.md",
    group: "messages",
    params: Params,
    responses: &[ok!("message")],
    serve: Php
);
