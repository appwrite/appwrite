//! `GET /v1/messaging/topics/:topicId/subscribers`:
//! `Modules/Messaging/Http/Topics/Subscribers/XList.php`.

use futures_util::{StreamExt, TryStreamExt};
use utopia_http::Response;

use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, ProjectUid, QueryList, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::SUBSCRIBERS_READ;
use crate::model::{Subscriber, SubscriberList, Topic};

params! { Params {
    topic_id: param!("topicId", ProjectUid, "Topic ID. The topic ID subscribed to."),
    queries: param!("queries", QueryList(&collections::SUBSCRIBERS, "Subscribers"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: targetId, topicId, userId, providerType"),
    search: param!("search", Text(256, ""), "Search term to filter your list results. Max length: 256 chars."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/messaging/topics/:topicId/subscribers",
    name: "listSubscribers",
    scopes: SUBSCRIBERS_READ,
    resource: "subscribers",
    summary: "List subscribers",
    description: "Get a list of all subscribers from the current Appwrite project.",
    group: "subscribers",
    params: Params,
    responses: &[ok!("subscriberList")],
    serve: Rust(action)
);

/// The most subscribers whose target and user are read at once; all but one take a branch of the
/// database's `fan_out`.
const READ_AT_ONCE: usize = 8;

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let topic = Topic::for_subscribers(&db, &params.topic_id).await?;
    let mut queries = params.queries;
    queries.search(&params.search);
    queries.push(topic.subscriber_filter());
    db.authorization().skip(queries.resolve_cursor::<Subscriber>(&db, "subscribers", "Subscriber", |_| true)).await?;
    let (subscribers, total) = context.search_page::<Subscriber>(&db, "subscribers", queries, params.total).await?;
    let branches = db.fan_out(subscribers.len().min(READ_AT_ONCE).saturating_sub(1));
    let width = 1 + branches.as_ref().map_or(0, |branches| branches.num_permits());
    let reads = subscribers.into_iter().map(|subscriber| subscriber.with_target(&db));
    let subscribers = futures_util::stream::iter(reads).buffered(width).try_collect().await?;
    drop(branches);
    Ok(context.ok(&SubscriberList { total, subscribers }))
}
