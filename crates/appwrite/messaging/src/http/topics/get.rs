//! `GET /v1/messaging/topics/:topicId`: `Modules/Messaging/Http/Topics/Get.php`.

use utopia_http::Response;

use appwrite_core::database::documents;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params};

use crate::TOPICS_READ;
use crate::model::Topic;

params! { Params {
    topic_id: param!("topicId", ProjectUid, "Topic ID."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/messaging/topics/:topicId",
    name: "getTopic",
    scopes: TOPICS_READ,
    resource: "topics",
    summary: "Get topic",
    description: "Get a topic by its unique ID.\n",
    group: "topics",
    params: Params,
    responses: &[ok!("topic")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let topic = documents::get::<Topic>(&db, "topics", &params.topic_id)
        .await?
        .ok_or_else(|| Error::new(ErrorType::TopicNotFound))?;
    Ok(context.ok(&topic))
}
