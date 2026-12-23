//! `DELETE /v1/messaging/topics/:topicId/subscribers/:subscriberId`:
//! `Modules/Messaging/Http/Topics/Subscribers/Delete.php`.

use utopia_database::{Database, Kind, Query, Value};
use utopia_http::Response;

use appwrite_core::database::filters;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, params};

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
    audit: ("subscriber.delete", "subscriber/{request.$subscriberId}"),
    resource: "subscribers",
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
    let subscriber = Subscriber::load(&db, &topic_id, &subscriber_id).await?;
    // The row's own type: its target may already be deleted.
    let total = Topic::total(subscriber.provider_type())?;

    context.commit();
    remove(&db, &subscriber_id, &topic_id, total).await?;
    // Membership is per user: another target of theirs may still be subscribed.
    let others = vec![topic.subscriber_filter(), Query::equal("userId", [subscriber.user_id()])];
    if db.authorization().skip(db.find_one("subscribers", others)).await?.is_empty() {
        context.mqtt_unsubscribe(subscriber.user_id(), &topic_id).await;
    }
    context.event_param("topicId", topic_id);
    context.event_param("subscriberId", subscriber_id);

    Ok(context.no_content())
}

/// Only the request that removed the row uncounts it, so concurrent deletes count once.
async fn remove(db: &Database, id: &str, topic_id: &str, total: &str) -> Result<()> {
    Box::pin(db.with_transaction(|| {
        Box::pin(async move {
            if !db.delete_document("subscribers", id).await? {
                return Ok(());
            }
            let decrease =
                db.decrease_document_attribute("topics", topic_id, total, Value::Int(1), Some(Value::Int(0)));
            match db.authorization().skip(db.skip_filters(Some(filters::TOPICS_SUBQUERIES), decrease)).await {
                // Already 0 after drift, or the topic was deleted meanwhile: the subscriber must still go.
                Err(error) if error.is_a(Kind::Limit) || error.is_a(Kind::NotFound) => Ok(()),
                result => result.map(drop),
            }
        })
    }))
    .await?;
    Ok(())
}
