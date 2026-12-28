//! What the list actions share: the page and its total, and queries on attributes the API and the
//! rows hold differently.

use utopia_database::{Database, Document, PermissionType, Query};
use utopia_query::{Method, Object, Value};

use appwrite_core::database::LIMIT_COUNT;
use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::documents::{is_text, sequence_text};
use appwrite_core::database::filters::VIDEOS_SUBQUERIES;
use appwrite_core::{Error, ErrorType, Result};

use crate::LIMIT_SUBQUERY;

/// A listed document as it is.
pub(crate) struct Row(pub(crate) Document);

impl From<&Document> for Row {
    fn from(document: &Document) -> Self {
        Self(document.clone())
    }
}

/// The page of `collection` that `queries` select, without the lists the `skipped` filters load,
/// and how many match when `total` is asked for. A cursor names a `label` that is `visible`.
pub(crate) async fn page(
    db: &Database,
    collection: &str,
    queries: &mut [Query],
    total: bool,
    label: &str,
    visible: impl Fn(&Document) -> bool,
    skipped: &[&str],
) -> Result<(Vec<Document>, i64)> {
    if let Some(id) = cursor_id(queries)? {
        let read = db.get_document(collection, &id, Vec::new(), false);
        let document = db.skip_filters(Some(VIDEOS_SUBQUERIES), read).await?;
        if document.is_empty() || !visible(&document) {
            return Err(Error::with_message(
                ErrorType::GeneralCursorNotFound,
                format!("{label} '{id}' for the 'cursor' value not found."),
            ));
        }
        set_cursor(queries, document);
    }
    let find = db.find(collection, queries.to_vec(), PermissionType::Read);
    let documents = db.skip_filters(Some(skipped), find).await?;
    let total =
        if total { db.count(collection, Query::group_by_type(queries)?.filters, Some(LIMIT_COUNT)).await? } else { 0 };
    Ok((documents, total))
}

/// The page of `video`'s own rows of `collection`, which the video's permissions already covered.
/// All of them unless the caller sets a limit.
pub(crate) async fn children(
    db: &Database,
    video: &Document,
    collection: &str,
    mut queries: Vec<Query>,
    total: bool,
    label: &str,
) -> Result<(Vec<Document>, i64)> {
    let sequence = sequence_text(video);
    queries.push(Query::equal("videoInternalId", [sequence.as_str()]));
    if !queries.iter().any(|query| query.method() == Method::Limit) {
        queries.push(Query::limit(LIMIT_SUBQUERY));
    }
    let visible = |child: &Document| is_text(child, "videoInternalId", &sequence);
    let page = page(db, collection, &mut queries, total, label, visible, VIDEOS_SUBQUERIES);
    db.authorization().skip(page).await
}

/// Runs `edit` on `query`, or on those a logical one holds in its values.
pub(crate) fn each(query: &mut utopia_query::Query, edit: fn(&mut utopia_query::Query)) {
    if !matches!(query.method(), Method::And | Method::Or) {
        return edit(query);
    }
    set_each_value(query, |_, value| {
        if let Value::Ext(Object::Query(child)) = value {
            each(child, edit);
        }
    });
}

/// Edits each of `query`'s values, given its position.
fn set_each_value(query: &mut utopia_query::Query, mut edit: impl FnMut(usize, &mut Value)) {
    let mut values = Vec::with_capacity(query.values().len());
    for (position, value) in query.values().values().enumerate() {
        let mut value = value.clone();
        edit(position, &mut value);
        values.push(value);
    }
    query.set_values(values.into_iter().collect());
}

/// `toStoredBitRates()`: rows hold kilobits per second, and callers filter on the bits per second
/// they are answered with. A rate between two stored ones rounds to the side that keeps the
/// comparison's meaning; none equals it.
pub(crate) fn store_bit_rate(query: &mut utopia_query::Query) {
    if !matches!(query.attribute(), "videoBitRate" | "audioBitRate") {
        return;
    }
    let method = query.method();
    let between = matches!(method, Method::Between | Method::NotBetween);
    set_each_value(query, |position, value| {
        let Value::Int(rate) = value else { return };
        let lower = matches!(method, Method::GreaterThanEqual | Method::LessThan) || (between && position == 0);
        let upper = matches!(method, Method::GreaterThan | Method::LessThanEqual) || between;
        *rate = match (*rate % 1000, lower, upper) {
            (0, ..) => *rate / 1000,
            (_, true, _) => rate.div_euclid(1000) + 1,
            (_, _, true) => rate.div_euclid(1000),
            _ => i64::MAX,
        };
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored(query: Query) -> Vec<i64> {
        let mut query = query;
        each(&mut query, store_bit_rate);
        let int = |value: &Value| if let Value::Int(value) = value { Some(*value) } else { None };
        query.values().values().filter_map(int).collect()
    }

    #[test]
    fn a_bit_rate_between_two_stored_ones_keeps_its_side() {
        assert_eq!(stored(Query::equal("videoBitRate", [890_000])), [890]);
        assert_eq!(stored(Query::equal("videoBitRate", [890_500])), [i64::MAX]);
        assert_eq!(stored(Query::greater_than("audioBitRate", 890_500)), [890]);
        assert_eq!(stored(Query::less_than_equal("videoBitRate", 890_500)), [890]);
        assert_eq!(stored(Query::greater_than_equal("videoBitRate", 890_500)), [891]);
        assert_eq!(stored(Query::less_than("videoBitRate", 890_500)), [891]);
        assert_eq!(stored(Query::between("videoBitRate", 890_500, 1_200_500)), [891, 1200]);
        assert_eq!(stored(Query::equal("width", [1280])), [1280]);
    }

    #[test]
    fn a_nested_query_is_edited_too() {
        let mut query = utopia_query::Query::or([utopia_query::Query::equal("videoBitRate", [890_000])]);
        each(&mut query, store_bit_rate);
        let Some(Value::Ext(Object::Query(child))) = query.values().values().next() else {
            panic!("no nested query");
        };
        assert_eq!(child.values().values().next(), Some(&Value::Int(890)));
    }
}
