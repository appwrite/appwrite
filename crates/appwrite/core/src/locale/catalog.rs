use crate::Result;
use crate::platform::params::StaticList;
use serde::de::DeserializeOwned;
use std::borrow::Cow;
use std::path::Path;
use utopia_database::Document;

pub(crate) async fn load<T: DeserializeOwned>(path: &Path) -> Option<Vec<T>> {
    let bytes = utopia_async::fs::read(path).await.ok()?;
    let items = serde_json::from_slice::<Vec<T>>(&bytes).ok()?;
    (!items.is_empty()).then_some(items)
}

// Keep the catalog in file order and borrow it directly until a query needs documents.
pub(super) async fn page<T: Clone + for<'a> From<&'a Document>>(
    items: &[T],
    queries: StaticList,
    total: bool,
    document: fn(&T) -> utopia_database::Result<Document>,
) -> Result<(Cow<'_, [T]>, i64)> {
    if queries.is_unfiltered() {
        return Ok((Cow::Borrowed(items), if total { items.len() as i64 } else { 0 }));
    }
    let documents = items.iter().map(document).collect::<utopia_database::Result<Vec<_>>>()?;
    let (page, total) = queries.find_page::<T>(documents, total).await?;
    Ok((Cow::Owned(page), total))
}
