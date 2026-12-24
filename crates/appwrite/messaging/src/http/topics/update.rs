//! `PATCH /v1/messaging/topics/:topicId`: `Modules/Messaging/Http/Topics/Update.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::database::documents;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params};

use crate::TOPICS_WRITE;
use crate::http::topics::fields::{
    MAX_QOS, NewDescription, NewName, NewSubscribe, PUSH_LEDGER_RETENTION, Setting, integer,
};
use crate::model::Topic;

params! { Params {
    topic_id: param!("topicId", ProjectUid, "Topic ID."),
    name: param!("name", NewName, "Topic Name."),
    subscribe: param!("subscribe", NewSubscribe, "An array of role strings with subscribe permission. By default all users are granted with any subscribe permission. [learn more about roles](https://appwrite.io/docs/permissions#permission-roles). Maximum of 100 roles are allowed, each 64 characters long."),
    qos: param!("qos", Setting(MAX_QOS), "MQTT delivery quality of service for this topic. 0 is fire-and-forget (delivered only to clients connected at publish time). 1 persists each message and replays it when a client reconnects without having acknowledged it. Null lets the subscriber choose."),
    expiry: param!("expiry", Setting(PUSH_LEDGER_RETENTION), "Message retention in seconds for offline delivery. Max 7 days (604800). Null inherits the lowest expiry of the project's enabled Appwrite providers, or the 7-day ledger window if none sets one."),
    description: param!("description", NewDescription, "Optional description for the topic."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/topics/:topicId",
    name: "updateTopic",
    scopes: TOPICS_WRITE,
    event: "topics.[topicId].update",
    audit: ("topic.update", "topic/{response.$id}"),
    resource: "topics",
    summary: "Update topic",
    description: "/docs/references/messaging/update-topic.md",
    group: "topics",
    params: Params,
    responses: &[ok!("topic")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        topic_id,
        name,
        subscribe,
        qos,
        expiry,
        description,
    } = params;

    let db = context.db()?;
    let topic = documents::get::<Topic>(&db, "topics", &topic_id).await?.ok_or_else(not_found)?;

    // Only what was sent: subscribers count themselves on this row at the same time.
    let mut updates = Document::default();
    if let Some(name) = name {
        updates.put("name", Value::from(name.as_str()));
    }
    if let Some(subscribe) = subscribe {
        updates.put("subscribe", documents::strings(&subscribe));
    }
    if let Some(description) = description {
        updates.put("description", Value::from(description.as_str()));
    }
    // An explicit null resets these two.
    if let Some(qos) = qos {
        updates.put("qos", integer(qos));
    }
    if let Some(expiry) = expiry {
        updates.put("expiry", integer(expiry));
    }

    context.commit();
    let updated = db.update_document("topics", topic.id(), updates).await?;
    // The topic was deleted meanwhile.
    if updated.is_empty() {
        return Err(not_found());
    }
    context.event_param("topicId", updated.id());

    Ok(context.ok(&Topic::from(&updated)))
}

fn not_found() -> Error {
    Error::new(ErrorType::TopicNotFound)
}
