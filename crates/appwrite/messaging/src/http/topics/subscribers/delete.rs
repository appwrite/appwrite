//! `DELETE /v1/messaging/topics/:topicId/subscribers/:subscriberId`:
//! `Modules/Messaging/Http/Topics/Subscribers/Delete.php`.

use utopia_database::{Database, Kind, Query, Value};
use utopia_http::Response;

use appwrite_core::database::filters;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result, params};

use crate::SUBSCRIBERS_WRITE;
use crate::model::{Subscriber, Topic};

params! { Params {
    topic_id: param!("topicId", ProjectUid, "Topic ID. The topic ID subscribed to."),
    subscriber_id: param!("subscriberId", ProjectUid, "Subscriber ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/messaging/topics/:topicId/subscribers/:subscriberId",
    name: "deleteSubscriber",
    scopes: SUBSCRIBERS_WRITE,
    event: "topics.[topicId].subscribers.[subscriberId].delete",
    audit: ("subscriber.delete", "subscriber/{request.subscriberId}"),
    resource: "subscribers",
    log_refusals: true,
    summary: "Delete subscriber",
    description: "/docs/references/messaging/delete-subscriber.md",
    group: "subscribers",
    auth: &["JWT", "Session", "Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { topic_id, subscriber_id } = params;

    let db = context.db()?;
    let topic = Topic::for_subscribers(&db, &topic_id).await?;
    let subscriber = Subscriber::load(&db, &topic, &subscriber_id).await?;
    // The row's own type: its target may already be deleted.
    let total = Topic::total(subscriber.provider_type())?;

    context.commit();
    if !remove(&db, subscriber.id(), topic.id(), total).await? {
        return Err(Error::new(ErrorType::SubscriberNotFound));
    }
    if !still_subscribed(&db, &topic, subscriber.user_id()).await {
        context.mqtt_unsubscribe(subscriber.user_id(), topic.id()).await;
    }
    context.event_param("topicId", topic.id());
    context.event_param("subscriberId", subscriber.id());

    Ok(context.no_content())
}

/// Membership is per user: another target of theirs may still be subscribed. The subscriber is
/// already removed, so a failed read ends the live subscription rather than the request.
async fn still_subscribed(db: &Database, topic: &Topic, user_id: &str) -> bool {
    let others = vec![topic.subscriber_filter(), Query::equal("userId", [user_id])];
    match db.authorization().skip(db.find_one("subscribers", others)).await {
        Ok(other) => !other.is_empty(),
        Err(error) => {
            tracing::error!(error = %error, "Failed to read the user's other subscribers");
            false
        }
    }
}

/// Whether this request removed the row. Only that one uncounts it, so concurrent deletes count
/// once.
async fn remove(db: &Database, id: &str, topic_id: &str, total: &str) -> Result<bool> {
    let removed = Box::pin(db.with_transaction(|| {
        Box::pin(async move {
            if !db.delete_document("subscribers", id).await? {
                return Ok(false);
            }
            let decrease =
                db.decrease_document_attribute("topics", topic_id, total, Value::Int(1), Some(Value::Int(0)));
            match db.authorization().skip(db.skip_filters(Some(filters::TOPICS_SUBQUERIES), decrease)).await {
                // Already 0 after drift, or the topic was deleted meanwhile: the subscriber must still go.
                Err(error) if error.is_a(Kind::Limit) || error.is_a(Kind::NotFound) => Ok(true),
                result => result.map(|_| true),
            }
        })
    }))
    .await?;
    Ok(removed)
}
