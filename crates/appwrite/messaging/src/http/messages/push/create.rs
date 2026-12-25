//! `POST /v1/messaging/messages/push`: `Modules/Messaging/Http/Messages/Push/Create.php`.

use utopia_database::Value;
use utopia_database::value::Array;
use utopia_http::Response;

use appwrite_core::platform::params::ProjectCustomId;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, params};

use crate::MESSAGES_WRITE;
use crate::http::messages::fields::{Badge, Data, Flag, Ids, ImageId, Priority, ScheduledAt, Text};
use crate::http::messages::files::{self, Image};
use crate::http::messages::write::{Kind, NewMessage, Recipients};

params! { Params {
    message_id: param!("messageId", ProjectCustomId, "Message ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    title: param!("title", Text(256, 1), "Title for push notification."),
    body: param!("body", Text(64230, 1), "Body for push notification."),
    topics: param!("topics", Ids, "List of Topic IDs."),
    users: param!("users", Ids, "List of User IDs."),
    targets: param!("targets", Ids, "List of Targets IDs."),
    data: param!("data", Data, "Additional key-value pair data for push notification."),
    action: param!("action", Text(256, 1), "Action for push notification."),
    image: param!("image", ImageId, "Image for push notification. Must be a compound bucket ID to file ID of a jpeg, png, or bmp image in Appwrite Storage. It should be formatted as <BUCKET_ID>:<FILE_ID>."),
    icon: param!("icon", Text(256, 1), "Icon for push notification. Available only for Android and Web Platform."),
    sound: param!("sound", Text(256, 1), "Sound for push notification. Available only for Android and iOS Platform."),
    color: param!("color", Text(256, 1), "Color for push notification. Available only for Android Platform."),
    tag: param!("tag", Text(256, 1), "Tag for push notification. Available only for Android Platform."),
    badge: param!("badge", Badge, "Badge for push notification. Available only for iOS Platform."),
    draft: param!("draft", Flag, "Is message a draft"),
    scheduled_at: param!("scheduledAt", ScheduledAt, "Scheduled delivery time for message in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. DateTime value must be in future."),
    content_available: param!("contentAvailable", Flag, "If set to true, the notification will be delivered in the background. Available only for iOS Platform."),
    critical: param!("critical", Flag, "If set to true, the notification will be marked as critical. This requires the app to have the critical notification entitlement. Available only for iOS Platform."),
    priority: param!("priority", Priority, "Set the notification priority. \"normal\" will consider device state and may not deliver notifications immediately. \"high\" will always attempt to immediately deliver the notification."),
    channel_id: param!("channelId", Text(256, 1), "ID of the notification channel to deliver the notification on. The app must have already created a channel with this ID, otherwise the channel from the app manifest is used. Available only for Android Platform."),
    mutable_content: param!("mutableContent", Flag, "If set to true, iOS runs the app's notification service extension before showing the notification, so it can change the content. Pushes with an image always set it. Available only for iOS Platform."),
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
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        message_id,
        title,
        body,
        topics,
        users,
        targets,
        data,
        action,
        image,
        icon,
        sound,
        color,
        tag,
        badge,
        draft,
        scheduled_at,
        content_available,
        critical,
        priority,
        channel_id,
        mutable_content,
    } = params;

    let db = context.db()?;
    let recipients = Recipients { topics, users, targets: targets.clone() };
    let message = NewMessage::new(message_id, Kind::Push, recipients, false, draft, scheduled_at)?;
    message.check_targets(&db, targets).await?;
    let image = if image.is_empty() {
        Value::Null
    } else {
        files::authorize(context, "Push notification images require the files.read scope.")?;
        Image::named(&db, &image).await?.sign(context, message.scheduled_at.as_deref())
    };

    // Only what is set, in PHP's order.
    let text = |text: &str| Value::from(text);
    let flag = |flag: bool| Value::Bool(flag);
    let fields = [
        ("title", text(&title)),
        ("body", text(&body)),
        ("data", data.unwrap_or(Value::Null)),
        ("action", text(&action)),
        ("image", image),
        ("icon", text(&icon)),
        ("sound", text(&sound)),
        ("color", text(&color)),
        ("tag", text(&tag)),
        // 0 is a badge too: it clears the app's.
        ("badge", if badge >= 0 { Value::Int(badge) } else { Value::Null }),
        ("contentAvailable", flag(content_available)),
        ("critical", flag(critical)),
        ("mutableContent", flag(mutable_content)),
        ("priority", text(&priority)),
        ("channelId", text(&channel_id)),
    ];
    let mut data = Array::new();
    for (key, value) in fields {
        if value.truthy() || matches!(value, Value::Int(_)) {
            data.set(key.into(), value);
        }
    }

    message.create(context, &db, data).await
}
