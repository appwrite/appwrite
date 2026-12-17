//! The cursor of a list endpoint (`Query::getCursorQueries()` and the
//! `Cursor` validator, as every `XList` action resolves it).

use utopia_database::validator::query::cursor::Cursor as CursorValidator;
use utopia_database::value::to_text;
use utopia_database::{Database, Document, Query, Value};
use utopia_query::Method;

use crate::{Error, ErrorType, Result};

/// The first cursor query's document id, checked by the `Cursor` validator.
pub fn cursor_id(queries: &[Query]) -> Result<Option<String>> {
    let Some(cursor) = queries.iter().find(|q| matches!(q.method(), Method::CursorAfter | Method::CursorBefore)) else {
        return Ok(None);
    };
    let validator = CursorValidator::default();
    if !validator.check(cursor) {
        return Err(Error::with_message(ErrorType::GeneralQueryInvalid, validator.description()));
    }
    Ok(Some(cursor.value().map(|v| to_text(&utopia_database::value::from_query(v))).unwrap_or_default()))
}

/// `$cursor->setValue($cursorDocument)` on the first cursor query.
pub fn set_cursor(queries: &mut [Query], document: Document) {
    if let Some(cursor) = queries.iter_mut().find(|q| matches!(q.method(), Method::CursorAfter | Method::CursorBefore))
    {
        cursor.set_value(utopia_database::value::to_query(&Value::from(document)));
    }
}

/// Resolves the cursor of a list to the document it names in
/// `collection`, or fails with `general_cursor_not_found` naming the
/// cursor as a `label`.
pub async fn resolve_cursor(db: &Database, collection: &str, queries: &mut [Query], label: &str) -> Result<()> {
    resolve_visible_cursor(db, collection, queries, label, |_| true).await
}

pub(crate) async fn resolve_visible_cursor(
    db: &Database,
    collection: &str,
    queries: &mut [Query],
    label: &str,
    visible: impl FnOnce(&Document) -> bool,
) -> Result<()> {
    let Some(id) = cursor_id(queries)? else {
        return Ok(());
    };
    let document = db.get_document(collection, &id, Vec::new(), false).await?;
    if document.is_empty() || !visible(&document) {
        return Err(Error::with_message(
            ErrorType::GeneralCursorNotFound,
            format!("{label} '{id}' for the 'cursor' value not found."),
        ));
    }
    set_cursor(queries, document);
    Ok(())
}

/// [`resolve_cursor`] with the cursor document read whatever the caller may read, as
/// `Authorization::skip(fn () => $dbForProject->getDocument(...))` does in the PHP lists
/// that skip authorization for their cursor (Messaging topics, subscribers, messages and
/// providers).
pub async fn resolve_cursor_skipping_authorization(
    db: &Database,
    collection: &str,
    queries: &mut [Query],
    label: &str,
) -> Result<()> {
    let Some(id) = cursor_id(queries)? else {
        return Ok(());
    };
    let document = db.authorization().skip(db.get_document(collection, &id, Vec::new(), false)).await?;
    if document.is_empty() {
        return Err(Error::with_message(
            ErrorType::GeneralCursorNotFound,
            format!("{label} '{id}' for the 'cursor' value not found."),
        ));
    }
    set_cursor(queries, document);
    Ok(())
}
