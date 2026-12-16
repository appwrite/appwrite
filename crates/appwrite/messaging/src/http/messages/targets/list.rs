//! `GET /v1/messaging/messages/:messageId/targets`:
//! `Modules/Messaging/Http/Messages/Targets/XList.php`.

use utopia_database::{PermissionType, Query, Value};
use utopia_http::Response;

use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::MESSAGES_READ;
use crate::model::{self, TARGET};
use appwrite_core::validators::uid_for;

pub const ROUTE: Route = route!(
    GET "/v1/messaging/messages/:messageId/targets",
    name: "listTargets",
    scopes: MESSAGES_READ,
    resource: "messages",
    action: action
);

/// `GET /v1/messaging/messages/:messageId/targets`: the targets the message names, none when it
/// names none.
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let message_id = context.required_str("messageId", &uid_for(&db))?;
    let mut queries = context.queries(&collections::TARGETS)?;
    let include_total = context.optional_bool("total", true)?;

    let message = db.get_document("messages", &message_id, Vec::new(), false).await?;
    if message.is_empty() {
        return Err(Error::new(ErrorType::MessageNotFound));
    }
    // `empty($targetIDs)`: unset, `null` or `[]`.
    // The stored IDs, an attribute of strings.
    let target_ids: Vec<String> = match message.get("targets") {
        Some(Value::Array(ids)) if !ids.is_empty() => ids.values().map(utopia_database::value::to_text).collect(),
        _ => return model::list(&TARGET, 0, &[]),
    };
    queries.push(Query::equal("$id", target_ids));

    if let Some(id) = cursor_id(&queries)? {
        let cursor = db.get_document("targets", &id, Vec::new(), false).await?;
        if cursor.is_empty() {
            return Err(Error::with_message(
                ErrorType::GeneralCursorNotFound,
                format!("Target '{id}' for the 'cursor' value not found."),
            ));
        }
        set_cursor(&mut queries, cursor);
    }
    let filters = Query::group_by_type(&queries)?.filters;
    let targets = db.find("targets", queries, PermissionType::Read).await?;
    let total = if include_total { db.count("targets", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    model::list(&TARGET, total, &targets)
}
