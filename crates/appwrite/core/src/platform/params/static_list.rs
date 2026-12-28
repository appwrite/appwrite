//! PHP's StaticList uses a request-local database only when a caller sends queries.
use super::{Context, Input, Queries, StaticQueryList};
use crate::database::{Databases, collections::StaticSchema, cursor, documents};
use crate::{Error, ErrorType, Result};
use std::collections::HashMap;
use std::sync::Arc;
use utopia_cache::Cache;
use utopia_database::{Collection, Database, Document, Query, adapter::memory::Memory, database::BATCH_SIZE};

/// Keep the schema used for validation with the queries that will run against it.
pub struct StaticList {
    schema: &'static StaticSchema,
    queries: Queries,
}

struct Id(String);

impl From<&Document> for Id {
    fn from(row: &Document) -> Self {
        Self(row.id().to_owned())
    }
}

impl Input for StaticQueryList {
    type Output = StaticList;

    fn read(&self, context: &mut Context, name: &str) -> Result<StaticList> {
        let queries = context.named_queries(name, &self.0.validator())?;
        Ok(StaticList { schema: self.0, queries: Queries(queries) })
    }
}

impl StaticList {
    pub fn is_unfiltered(&self) -> bool {
        self.queries.0.is_empty()
    }

    /// The matching `items`, each found by the `$id` of its `document`, which holds only what can be queried.
    pub async fn page<T>(
        self,
        items: Vec<T>,
        total: bool,
        document: fn(&T) -> utopia_database::Result<Document>,
    ) -> Result<(Vec<T>, i64)> {
        if self.is_unfiltered() {
            let size = items.len() as i64;
            return Ok((items, if total { size } else { 0 }));
        }

        let rows = items.iter().map(document).collect::<utopia_database::Result<Vec<_>>>()?;
        let mut items: HashMap<String, T> = rows.iter().map(|row| row.id().to_owned()).zip(items).collect();
        let (page, total) = self.find_page::<Id>(rows, total).await?;
        let page = page
            .into_iter()
            .map(|Id(id)| items.remove(&id).ok_or_else(|| Error::new(ErrorType::GeneralServerError)))
            .collect::<Result<_>>()?;
        Ok((page, total))
    }

    /// Preserve config order and return the entire list unless the caller limits it.
    pub async fn find_page<T: for<'a> From<&'a Document>>(
        self,
        rows: Vec<Document>,
        total: bool,
    ) -> Result<(Vec<T>, i64)> {
        let Self { schema, mut queries } = self;
        let size = rows.len() as i64;
        if queries.0.is_empty() {
            return Ok((documents::all(&rows), if total { size } else { 0 }));
        }

        let name = schema.collection;
        let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
        let db = Database::new(Arc::new(Memory::new()), cache);
        // Only public configuration documents are loaded into this isolated database.
        db.set_authorization(Databases::unchecked()).set_database(name).set_namespace(name);
        db.create(None).await?;
        let collection =
            Collection::create(name, name, (schema.attributes)(), vec![], None, false, Default::default())?;
        db.create_collection(collection).await?;
        db.create_documents(name, rows, BATCH_SIZE, None).await?;

        if let Some(id) = cursor::cursor_id(&queries.0)? {
            let row = db.get_document(name, &id, vec![], false).await?;
            if row.is_empty() {
                return Err(Error::with_message(
                    ErrorType::GeneralCursorNotFound,
                    format!("Document '{id}' in '{name}' for the 'cursor' value not found."),
                ));
            }
            cursor::set_cursor(&mut queries.0, row);
        }
        if !queries.0.iter().any(|query| query.method() == utopia_query::Method::Limit) {
            queries.push(Query::limit(size.max(1)));
        }
        queries.find_page(&db, name, total).await
    }
}
