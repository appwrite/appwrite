use appwrite_core::platform::Route;
use appwrite_core::{param, params};

use crate::MESSAGES_WRITE;
use crate::http::fields::Field;
use crate::http::messages::fields::{Create, Field as Message};

params! { spec Params {
    param!("messageId", Field::ProjectCustomId, "Message ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("title", Create(Message::Text(256, 1)), "Title for push notification."),
    param!("body", Create(Message::Text(64230, 1)), "Body for push notification."),
    param!("topics", Create(Message::Recipients), "List of Topic IDs."),
    param!("users", Create(Message::Recipients), "List of User IDs."),
    param!("targets", Create(Message::Recipients), "List of Targets IDs."),
    param!("data", Create(Message::Data), "Additional key-value pair data for push notification."),
    param!("action", Create(Message::Text(256, 1)), "Action for push notification."),
    param!("image", Create(Message::Image), "Image for push notification. Must be a compound bucket ID to file ID of a jpeg, png, or bmp image in Appwrite Storage. It should be formatted as <BUCKET_ID>:<FILE_ID>."),
    param!("icon", Create(Message::Text(256, 1)), "Icon for push notification. Available only for Android and Web Platform."),
    param!("sound", Create(Message::Text(256, 1)), "Sound for push notification. Available only for Android and iOS Platform."),
    param!("color", Create(Message::Text(256, 1)), "Color for push notification. Available only for Android Platform."),
    param!("tag", Create(Message::Text(256, 1)), "Tag for push notification. Available only for Android Platform."),
    param!("badge", Create(Message::Badge), "Badge for push notification. Available only for iOS Platform."),
    param!("draft", Create(Message::Flag), "Is message a draft"),
    param!("scheduledAt", Create(Message::ScheduledAt), "Scheduled delivery time for message in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. DateTime value must be in future."),
    param!("contentAvailable", Create(Message::Flag), "If set to true, the notification will be delivered in the background. Available only for iOS Platform."),
    param!("critical", Create(Message::Flag), "If set to true, the notification will be marked as critical. This requires the app to have the critical notification entitlement. Available only for iOS Platform."),
    param!("priority", Create(Message::Priority), "Set the notification priority. \"normal\" will consider device state and may not deliver notifications immediately. \"high\" will always attempt to immediately deliver the notification."),
    param!("channelId", Create(Message::Text(256, 1)), "ID of the notification channel to deliver the notification on. The app must have already created a channel with this ID, otherwise the channel from the app manifest is used. Available only for Android Platform."),
    param!("mutableContent", Create(Message::Flag), "If set to true, iOS runs the app's notification service extension before showing the notification, so it can change the content. Pushes with an image always set it. Available only for iOS Platform."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/messages/push",
    name: "createPush",
    scopes: MESSAGES_WRITE,
    event: "messages.[messageId].create",
    audit: ("message.create", "message/{response.$id}"),
    resource: "messages",
    summary: "Create push notification",
    description: "/docs/references/messaging/create-push.md",
    group: "messages",
    params: Params,
    responses: &[(201, "message")],
    request_examples: serde_json::json!({
        "draft": {
            "summary": "Create a push notification draft without sending it",
            "value": {"messageId": "<MESSAGE_ID>", "title": "Welcome", "body": "Welcome to our app.", "draft": true},
        },
    }),
    serve: Php
);
