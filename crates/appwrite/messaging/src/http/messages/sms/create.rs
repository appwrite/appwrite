//! `POST /v1/messaging/messages/sms`: `Modules/Messaging/Http/Messages/Sms/Create.php`.

use utopia_database::Value;
use utopia_database::value::Array;
use utopia_http::Response;

use appwrite_core::platform::params::{ProjectCustomId, RequiredText};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, params};

use crate::MESSAGES_WRITE;
use crate::http::messages::fields::{Flag, Ids, ScheduledAt};
use crate::http::messages::write::{Kind, NewMessage, Recipients};

params! { Params {
    message_id: param!("messageId", ProjectCustomId, "Message ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    content: param!("content", RequiredText(64230), "SMS Content."),
    topics: param!("topics", Ids, "List of Topic IDs."),
    users: param!("users", Ids, "List of User IDs."),
    targets: param!("targets", Ids, "List of Targets IDs."),
    draft: param!("draft", Flag, "Is message a draft"),
    scheduled_at: param!("scheduledAt", ScheduledAt, "Scheduled delivery time for message in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. DateTime value must be in future."),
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
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        message_id,
        content,
        topics,
        users,
        targets,
        draft,
        scheduled_at,
    } = params;

    let db = context.db()?;
    let recipients = Recipients { topics, users, targets: targets.clone() };
    let message = NewMessage::new(message_id, Kind::Sms, recipients, false, draft, scheduled_at)?;
    message.check_targets(&db, targets).await?;

    let mut data = Array::new();
    data.set("content".into(), Value::from(content.as_str()));

    message.create(context, &db, data).await
}
