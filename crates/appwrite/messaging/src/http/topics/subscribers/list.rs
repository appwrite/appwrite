//! `GET /v1/messaging/topics/:topicId/subscribers`:
//! `Modules/Messaging/Http/Topics/Subscribers/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::database::cursor::resolve_cursor_skipping_authorization;
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

use super::with_target;
use crate::SUBSCRIBERS_READ;
use crate::model::{self, SUBSCRIBER};
use appwrite_core::database::documents::sequence_text;
use appwrite_core::validators::uid_for;

pub const ROUTE: Route = route!(
    GET "/v1/messaging/topics/:topicId/subscribers",
    name: "listSubscribers",
    scopes: SUBSCRIBERS_READ,
    resource: "subscribers",
    action: action
);

/// `GET /v1/messaging/topics/:topicId/subscribers`: the topic's subscribers, each with its target
/// and its user's name, read together (`batch()`).
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let topic_id = context.required_str("topicId", &uid_for(&db))?;
    let mut queries = context.queries(&collections::SUBSCRIBERS)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;

    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }
    let topic = db.authorization().skip(db.get_document("topics", &topic_id, Vec::new(), false)).await?;
    if topic.is_empty() {
        return Err(Error::new(ErrorType::TopicNotFound));
    }
    queries.push(Query::equal("topicInternalId", [sequence_text(&topic)]));

    resolve_cursor_skipping_authorization(&db, "subscribers", &mut queries, "Subscriber").await?;
    let filters = Query::group_by_type(&queries)?.filters;
    let subscribers = db.find("subscribers", queries, PermissionType::Read).await?;
    let subscribers =
        futures_util::future::try_join_all(subscribers.into_iter().map(|subscriber| with_target(&db, subscriber)))
            .await?;
    let total = if include_total { db.count("subscribers", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    model::list(&SUBSCRIBER, total, &subscribers)
}
