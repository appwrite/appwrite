//! `PATCH /v1/messaging/messages/push/:messageId`: `Modules/Messaging/Http/Messages/Push/Update.php`.

use utopia_database::Value;
use utopia_http::Response;

use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::MESSAGES_WRITE;
use crate::http::messages::fields::{Data, NewBadge, NewFlag, NewIds, NewImageId, NewPriority, NewText, ScheduledAt};
use crate::http::messages::files::{self, Image};
use crate::http::messages::write::{Changes, Kind, Revision};

params! { Params {
    message_id: param!("messageId", ProjectUid, "Message ID."),
    topics: param!("topics", NewIds, "List of Topic IDs."),
    users: param!("users", NewIds, "List of User IDs."),
    targets: param!("targets", NewIds, "List of Targets IDs."),
    title: param!("title", NewText(256, 1), "Title for push notification."),
    body: param!("body", NewText(64230, 1), "Body for push notification."),
    data: param!("data", Data, "Additional Data for push notification."),
    action: param!("action", NewText(256, 1), "Action for push notification."),
    image: param!("image", NewImageId, "Image for push notification. Must be a compound bucket ID to file ID of a jpeg, png, or bmp image in Appwrite Storage. It should be formatted as <BUCKET_ID>:<FILE_ID>."),
    icon: param!("icon", NewText(256, 1), "Icon for push notification. Available only for Android and Web platforms."),
    sound: param!("sound", NewText(256, 1), "Sound for push notification. Available only for Android and iOS platforms."),
    color: param!("color", NewText(256, 1), "Color for push notification. Available only for Android platforms."),
    tag: param!("tag", NewText(256, 1), "Tag for push notification. Available only for Android platforms."),
    badge: param!("badge", NewBadge, "Badge for push notification. Available only for iOS platforms."),
    draft: param!("draft", NewFlag, "Is message a draft"),
    scheduled_at: param!("scheduledAt", ScheduledAt, "Scheduled delivery time for message in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. DateTime value must be in future."),
    content_available: param!("contentAvailable", NewFlag, "If set to true, the notification will be delivered in the background. Available only for iOS Platform."),
    critical: param!("critical", NewFlag, "If set to true, the notification will be marked as critical. This requires the app to have the critical notification entitlement. Available only for iOS Platform."),
    priority: param!("priority", NewPriority, "Set the notification priority. \"normal\" will consider device battery state and may send notifications later. \"high\" will always attempt to immediately deliver the notification."),
    channel_id: param!("channelId", NewText(256, 0), "ID of the notification channel to deliver the notification on. The app must have already created a channel with this ID, otherwise the channel from the app manifest is used. Pass an empty string to clear it. Available only for Android platforms."),
    mutable_content: param!("mutableContent", NewFlag, "If set to true, iOS runs the app's notification service extension before showing the notification, so it can change the content. Pushes with an image always set it. Available only for iOS Platform."),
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
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        message_id,
        topics,
        users,
        targets,
        title,
        body,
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
    let changes = Changes { topics, users, targets, draft, scheduled_at };
    let revision = Revision::load(context, &db, &message_id, Kind::Push, changes, None, None).await?;
    let mut fields = revision.data();
    let stored = fields.get_str("image").filter(|image| image.truthy()).cloned();
    if image.is_some() || stored.is_some() {
        files::authorize(context, "Push notification images require the files.read scope.")?;
    }
    let image = match (image, stored) {
        (Some(image), _) => Some(Image::named(&db, &image).await?),
        (None, Some(stored)) => Some(Image::stored(&db, &stored).await?),
        (None, None) => None,
    };

    // Only an empty text that is sent clears it: "0" is a channel.
    let clears_channel = channel_id.as_deref() == Some("");
    let text = |text: Option<String>| text.map(|text| Value::from(text.as_str()));
    let sent = [
        ("title", text(title)),
        ("body", text(body)),
        ("data", data),
        ("action", text(action)),
        ("icon", text(icon)),
        ("sound", text(sound)),
        ("color", text(color)),
        ("tag", text(tag)),
        ("badge", badge.map(Value::Int)),
        ("contentAvailable", content_available.map(Value::Bool)),
        ("critical", critical.map(Value::Bool)),
        ("mutableContent", mutable_content.map(Value::Bool)),
        ("priority", text(priority)),
        ("channelId", text(channel_id)),
        // Signed again by every update: its token ends with the delivery it is for.
        ("image", image.map(|image| image.sign(context, revision.scheduled_at()))),
    ];
    for (key, value) in sent {
        if let Some(value) = value {
            fields.set(key.into(), value);
        }
    }
    if clears_channel {
        fields.remove(&"channelId".into());
    }

    revision.save(context, &db, fields).await
}
