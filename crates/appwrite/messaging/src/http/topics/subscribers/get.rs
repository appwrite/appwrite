//! `GET /v1/messaging/topics/:topicId/subscribers/:subscriberId`:
//! `Modules/Messaging/Http/Topics/Subscribers/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::SUBSCRIBERS_READ;
use crate::model::{Subscriber, Topic};

params! { Params {
    topic_id: param!("topicId", ProjectUid, "Topic ID. The topic ID subscribed to."),
    subscriber_id: param!("subscriberId", ProjectUid, "Subscriber ID."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/messaging/topics/:topicId/subscribers/:subscriberId",
    name: "getSubscriber",
    scopes: SUBSCRIBERS_READ,
    resource: "subscribers",
    summary: "Get subscriber",
    description: "Get a subscriber by its unique ID.\n",
    group: "subscribers",
    params: Params,
    responses: &[ok!("subscriber")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let topic = Topic::for_subscribers(&db, &params.topic_id).await?;
    let subscriber = Subscriber::load(&db, &topic, &params.subscriber_id).await?;
    let subscriber = subscriber.with_target(&db).await?;
    Ok(context.ok(&subscriber))
}
