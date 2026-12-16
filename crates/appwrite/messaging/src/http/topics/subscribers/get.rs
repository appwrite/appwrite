//! `GET /v1/messaging/topics/:topicId/subscribers/:subscriberId`:
//! `Modules/Messaging/Http/Topics/Subscribers/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

use super::with_target;
use crate::SUBSCRIBERS_READ;
use crate::model::{self, SUBSCRIBER};
use appwrite_core::database::documents::is_text;
use appwrite_core::validators::uid_for;

pub const ROUTE: Route = route!(
    GET "/v1/messaging/topics/:topicId/subscribers/:subscriberId",
    name: "getSubscriber",
    scopes: SUBSCRIBERS_READ,
    resource: "subscribers",
    action: action
);

/// `GET /v1/messaging/topics/:topicId/subscribers/:subscriberId`: a subscriber of the topic, with
/// its target and its user's name.
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let topic_id = context.required_str("topicId", &uid_for(&db))?;
    let subscriber_id = context.required_str("subscriberId", &uid_for(&db))?;

    let topic = db.authorization().skip(db.get_document("topics", &topic_id, Vec::new(), false)).await?;
    if topic.is_empty() {
        return Err(Error::new(ErrorType::TopicNotFound));
    }
    let subscriber = db.get_document("subscribers", &subscriber_id, Vec::new(), false).await?;
    if subscriber.is_empty() || !is_text(&subscriber, "topicId", &topic_id) {
        return Err(Error::new(ErrorType::SubscriberNotFound));
    }
    let subscriber = with_target(&db, subscriber).await?;
    model::one(&SUBSCRIBER, &subscriber)
}
