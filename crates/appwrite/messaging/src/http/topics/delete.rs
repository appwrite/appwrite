//! `DELETE /v1/messaging/topics/:topicId`: `Modules/Messaging/Http/Topics/Delete.php`.

use utopia_database::Value;
use utopia_http::Response;

use appwrite_core::database::documents::sequence_text;
use appwrite_core::event::delete_message;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result, params};

use crate::TOPICS_WRITE;

params! { Params {
    topic_id: param!("topicId", ProjectUid, "Topic ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/messaging/topics/:topicId",
    name: "deleteTopic",
    scopes: TOPICS_WRITE,
    event: "topics.[topicId].delete",
    audit: ("topic.delete", "topic/{request.topicId}"),
    resource: "topics",
    summary: "Delete topic",
    description: "/docs/references/messaging/delete-topic.md",
    group: "topics",
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let mut topic = db.get_document("topics", &params.topic_id, Vec::new(), false).await?;
    if topic.is_empty() {
        return Err(Error::new(ErrorType::TopicNotFound));
    }

    // The deletes worker removes the topic's subscribers by its internal ID, which PHP sends as text.
    let sequence = sequence_text(&topic);
    topic.put("$sequence", Value::from(sequence.as_str()));
    let document = php_std::Value::Array(topic.plain_copy()).to_json();
    let message = delete_message(&context.project().message_payload(), "topic", document);

    context.commit();
    db.delete_document("topics", topic.id()).await?;
    if let Err(error) = context.publisher().publish_value(&context.config().queue_deletes, message).await {
        tracing::error!(error, project = context.project().id, topic = sequence, "Topic cleanup not queued");
        return Err(Error::internal("Could not queue the topic's cleanup"));
    }
    context.event_param("topicId", topic.id());

    Ok(context.no_content())
}
