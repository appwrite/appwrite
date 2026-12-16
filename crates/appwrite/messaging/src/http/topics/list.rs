//! `GET /v1/messaging/topics`: `Modules/Messaging/Http/Topics/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::database::cursor::resolve_cursor_skipping_authorization;
use appwrite_core::database::filters::TOPICS_SUBQUERIES;
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};

use crate::TOPICS_READ;
use crate::model::{self, TOPIC};

pub const ROUTE: Route = route!(
    GET "/v1/messaging/topics",
    name: "listTopics",
    scopes: TOPICS_READ,
    resource: "topics",
    action: action
);

/// `GET /v1/messaging/topics`: the topics, read without their targets (`APP_TOPICS_SUBQUERIES`),
/// which the model does not show.
pub async fn action(context: &mut Context) -> Result<Response> {
    let mut queries = context.queries(&collections::TOPICS)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;

    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }
    let db = context.db()?;
    resolve_cursor_skipping_authorization(&db, "topics", &mut queries, "Topic").await?;
    let filters = Query::group_by_type(&queries)?.filters;
    let topics = db.skip_filters(Some(TOPICS_SUBQUERIES), db.find("topics", queries, PermissionType::Read)).await?;
    let total = if include_total { db.count("topics", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    model::list(&TOPIC, total, &topics)
}
