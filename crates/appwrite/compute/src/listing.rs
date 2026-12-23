//! Shared paging for functions and sites. The renderer needs the original documents
//! so it can apply edition-specific attributes and response format filters.
use appwrite_core::Result;
use appwrite_core::database::{LIMIT_COUNT, cursor::resolve_cursor};
use appwrite_core::platform::params::Queries;
use utopia_database::{Database, Document, PermissionType, Query};

pub async fn page(
    db: &Database,
    collection: &str,
    label: &str,
    queries: Queries,
    total: bool,
) -> Result<(Vec<Document>, i64)> {
    let mut queries = queries.into_inner();
    resolve_cursor(db, collection, &mut queries, label).await?;
    let filters = Query::group_by_type(&queries)?.filters;
    let items = db.find(collection, queries, PermissionType::Read).await?;
    let count = if total { db.count(collection, filters, Some(LIMIT_COUNT)).await? } else { 0 };
    Ok((items, count))
}
