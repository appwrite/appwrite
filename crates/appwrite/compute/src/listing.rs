//! Shared paging for functions and sites. The renderer needs the original documents
//! so it can apply edition-specific attributes and response format filters.
use appwrite_core::Result;
use appwrite_core::database::cursor::resolve_cursor;
use appwrite_core::platform::ActionContext;
use appwrite_core::platform::params::Queries;
use utopia_database::{Database, Document};

pub async fn page(
    context: &ActionContext<'_>,
    db: &Database,
    collection: &str,
    label: &str,
    queries: Queries,
    total: bool,
) -> Result<(Vec<Document>, i64)> {
    let mut queries = queries.into_inner();
    resolve_cursor(db, collection, &mut queries, label).await?;
    Ok(context.search(db, collection, queries, total).await?)
}
