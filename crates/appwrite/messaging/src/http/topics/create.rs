//! `POST /v1/messaging/topics`: `Modules/Messaging/Http/Topics/Create.php`.

use utopia_database::{Document, Kind, Value};
use utopia_http::Response;

use appwrite_core::database::{documents, unique_id};
use appwrite_core::platform::params::{ProjectCustomId, RequiredText};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result, params};

use crate::TOPICS_WRITE;
use crate::http::topics::fields::{Description, MAX_QOS, PUSH_LEDGER_RETENTION, Setting, Subscribe, integer};
use crate::model::Topic;

params! { Params {
    topic_id: param!("topicId", ProjectCustomId, "Topic ID. Choose a custom Topic ID or a new Topic ID."),
    name: param!("name", RequiredText(128), "Topic Name."),
    subscribe: param!("subscribe", Subscribe, "An array of role strings with subscribe permission. By default all users are granted with any subscribe permission. [learn more about roles](https://appwrite.io/docs/permissions#permission-roles). Maximum of 100 roles are allowed, each 64 characters long."),
    qos: param!("qos", Setting(MAX_QOS), "MQTT delivery quality of service for this topic. 0 is fire-and-forget (delivered only to clients connected at publish time). 1 persists each message and replays it when a client reconnects without having acknowledged it. Null lets the subscriber choose."),
    expiry: param!("expiry", Setting(PUSH_LEDGER_RETENTION), "Message retention in seconds for offline delivery. Max 7 days (604800). Null inherits the lowest expiry of the project's enabled Appwrite providers, or the 7-day ledger window if none sets one."),
    description: param!("description", Description, "Optional description for the topic."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/topics",
    name: "createTopic",
    scopes: TOPICS_WRITE,
    event: "topics.[topicId].create",
    audit: ("topic.create", "topic/{response.$id}"),
    resource: "topics",
    summary: "Create topic",
    description: "/docs/references/messaging/create-topic.md",
    group: "topics",
    params: Params,
    responses: &[(201, "topic")],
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

    // Resolve unique() once, outside transaction retries.
    let id = if topic_id == "unique()" { unique_id() } else { topic_id };
    let mut row = Document::default();
    row.put("$id", Value::from(id.as_str()));
    row.put("name", Value::from(name.as_str()));
    row.put("description", Value::from(description.as_str()));
    row.put("subscribe", documents::strings(&subscribe));
    row.put("qos", integer(qos.flatten()));
    row.put("expiry", integer(expiry.flatten()));

    context.commit();
    let topic = match db.create_document("topics", row).await {
        Err(error) if error.is_a(Kind::Duplicate) => return Err(Error::new(ErrorType::TopicAlreadyExists)),
        result => Topic::from(&result?),
    };
    context.event_param("topicId", topic.id());

    Ok(context.created(&topic))
}
