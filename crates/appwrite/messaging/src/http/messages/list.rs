//! `GET /v1/messaging/messages`: `Modules/Messaging/Http/Messages/XList.php`.

use utopia_database::{PermissionType, Query};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

use super::redact_image_url;
use crate::MESSAGES_READ;
use crate::model::{self, MESSAGE};

pub const ROUTE: Route = route!(
    GET "/v1/messaging/messages",
    name: "listMessages",
    scopes: MESSAGES_READ,
    resource: "messages",
    action: action
);

/// `GET /v1/messaging/messages`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let mut queries = context.queries(&collections::MESSAGES)?;
    let search = context.optional_str("search", "", &Text::new(256))?.unwrap_or_default();
    let include_total = context.optional_bool("total", true)?;

    if !search.is_empty() {
        queries.push(Query::search("search", &search));
    }
    let db = context.db()?;
    if let Some(id) = cursor_id(&queries)? {
        let cursor = db.authorization().skip(db.get_document("messages", &id, Vec::new(), false)).await?;
        if cursor.is_empty() {
            return Err(Error::with_message(
                ErrorType::GeneralCursorNotFound,
                format!("Message '{id}' for the 'cursor' value not found."),
            ));
        }
        set_cursor(&mut queries, cursor);
    }
    let filters = Query::group_by_type(&queries)?.filters;
    let messages = db.find("messages", queries, PermissionType::Read).await?;
    let total = if include_total { db.count("messages", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    let messages: Vec<_> = messages.into_iter().map(|message| redact_image_url(context, message)).collect();
    model::list(&MESSAGE, total, &messages)
}
