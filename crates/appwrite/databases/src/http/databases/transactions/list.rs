//! Transaction lists for Databases and TablesDB (Transactions/XList.php).

use appwrite_core::database::collections::Schema;
use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::rules::{Content, Plain, key};
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::{PermissionType, Query};
use utopia_http::{Method, Response};
use utopia_query::schema::ColumnType;

use super::GROUPS;
use super::get::SCOPES;
use crate::api::ALLOWED_TYPES;
use crate::{LABELS, model, transaction};

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/databases/transactions",
    namespace: "databases",
    name: "listDatabasesTransactions",
    sdk: "listTransactions",
    scopes: SCOPES,
    groups: GROUPS,
    labels: LABELS,
    action: action,
);

const TRANSACTIONS: Schema =
    Schema { attributes: &[("status", ColumnType::String, false), ("expiresAt", ColumnType::Datetime, false)] };

pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let mut queries = context.queries(&TRANSACTIONS)?;
    let include_total = context.optional_bool("total", true)?;
    if let Some(id) = cursor_id(&queries)? {
        let cursor = db.get_document("transactions", &id, Vec::new(), false).await?;
        if cursor.is_empty() || transaction::mismatch(&cursor) {
            return Err(Error::with_message(
                ErrorType::GeneralCursorNotFound,
                format!("Transaction '{id}' for the 'cursor' value not found."),
            ));
        }
        set_cursor(&mut queries, cursor);
    }

    // Transactions stored before the type field was introduced belong to the legacy family.
    queries.push(Query::or([Query::equal("type", ALLOWED_TYPES), Query::is_null("type")]));
    let docs = db.find("transactions", queries.clone(), PermissionType::Read).await?;
    let total = if include_total { db.count("transactions", queries, None).await? } else { 0 };
    let items = docs.iter().map(|doc| Plain::Array(super::content(doc))).collect();
    let mut list = Content::new();
    list.set(key("total"), Plain::Int(total));
    list.set(key("transactions"), Plain::Array(Content::from_list(items)));
    model::json(&list)
}
