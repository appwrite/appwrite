//! `GET /v1/messaging/topics/:topicId/subscribers`:
//! `Modules/Messaging/Http/Topics/Subscribers/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

use super::with_target;
use crate::SUBSCRIBERS_READ;
use crate::http::{sequence, uid};
use crate::model::{self, SUBSCRIBER};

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
    let topic_id = context.required_str("topicId", &uid(&db))?;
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
    queries.push(Query::equal("topicInternalId", [sequence(&topic)]));

    if let Some(id) = cursor_id(&queries)? {
        let cursor = db.authorization().skip(db.get_document("subscribers", &id, Vec::new(), false)).await?;
        if cursor.is_empty() {
            return Err(Error::with_message(
                ErrorType::GeneralCursorNotFound,
                format!("Subscriber '{id}' for the 'cursor' value not found."),
            ));
        }
        set_cursor(&mut queries, cursor);
    }
    let filters = Query::group_by_type(&queries)?.filters;
    let subscribers = db.find("subscribers", queries, PermissionType::Read).await?;
    let subscribers =
        futures_util::future::try_join_all(subscribers.into_iter().map(|subscriber| with_target(&db, subscriber)))
            .await?;
    let total = if include_total { db.count("subscribers", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    model::list(&SUBSCRIBER, total, &subscribers)
}
