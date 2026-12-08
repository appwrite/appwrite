//! `GET /v1/messaging/topics/:topicId`: `Modules/Messaging/Http/Topics/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::TOPICS_READ;
use crate::http::uid;
use crate::model::{self, TOPIC};

pub const ROUTE: Route = route!(
    GET "/v1/messaging/topics/:topicId",
    name: "getTopic",
    scopes: TOPICS_READ,
    resource: "topics",
    action: action
);

/// `GET /v1/messaging/topics/:topicId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let topic_id = context.required_str("topicId", &uid(&db))?;

    let topic = db.get_document("topics", &topic_id, Vec::new(), false).await?;
    if topic.is_empty() {
        return Err(Error::new(ErrorType::TopicNotFound));
    }
    model::one(&TOPIC, &topic)
}
