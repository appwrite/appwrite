//! [`Overlay`]: an adapter that runs writes as a dry run over another one.
//!
//! The overlay reads the adapter under it and never writes to it. Every
//! document write goes to a [`Buffer`] instead, and later reads see it:
//! a document the buffer holds is read from the buffer, one it holds as
//! absent is not found, and any other is read from the adapter under it.
//! The buffer keeps the writes in order ([`Buffer::writes`]), which is the
//! dry run's result.
//!
//! A buffer can be seeded ([`Buffer::seed`]) with documents as they were
//! at some earlier point, or absent, so that a write already applied to
//! the adapter under it can be run again from the state it started from.
//!
//! The overlay shares the [`State`] of the adapter under it, so the
//! database's settings (namespace, tenant, authorization, timeouts,
//! transforms, write hooks, read-only) reach that adapter unchanged. A
//! read-only adapter under an overlay stays read-only: the overlay gives
//! it nothing to refuse.
//!
//! What is exact and what is not:
//!
//! * `getDocument`, document creates, updates and deletes: exact for the
//!   documents themselves. `$sequence` of a created document is the one
//!   the adapter under it stores for that id when it has one (a write
//!   replayed after it was applied), else a number no row has.
//! * `find` and `count` over a collection the buffer holds documents of:
//!   the rows of the adapter under it, without those the buffer holds,
//!   then the buffer's that match, filtered, ordered and paged by the
//!   Memory adapter's rules. Collation, full-text ranking and the
//!   permissions of buffered rows follow Memory, not the SQL engine.
//! * Unique indexes: checked with a `find` per index, so by query
//!   equality, not by the engine's index.
//! * Transactions: a savepoint of the buffer, counted in the shared
//!   state as the engines count theirs; no isolation from other
//!   connections, and no locks.
//! * `sum` over a collection the buffer holds documents of, schema
//!   changes, raw statements, relationships and upserts are refused.
//!
//! Rust only.

use std::any::Any;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard};

use async_trait::async_trait;
use utopia_query::schema::{ColumnType, IndexType};
use utopia_query::{CursorDirection, Method};

use super::memory::query::{apply_cursor, apply_ordering, matches_all, slice};
use super::memory::store::k;
use super::{
    Adapter, Casting, Connection, Find, Limits, QueryBuilder, RawQuery, Relationships, Schemaless, Spatial, State,
    Timeouts, Upserts,
};
use crate::attribute::Attribute;
use crate::collection::Collection;
use crate::document::{self, Document};
use crate::error::{Error, Kind, Result};
use crate::index::Index;
use crate::permission::PermissionType;
use crate::query::Query;
use crate::schema;
use crate::storage;
use crate::value::{Array, Value};

/// The first `$sequence` given to a created document the adapter under the
/// overlay has no row for: far above any row's.
pub const FIRST_SEQUENCE: i64 = 9_000_000_000_000_000;

/// The row key the overlay marks a row with while it orders and pages.
const MARK: &str = "__overlay";

/// What a buffered write did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// A document was created.
    Create,
    /// A document was updated.
    Update,
    /// A document was deleted.
    Delete,
}

impl Op {
    /// `create`, `update` or `delete`.
    pub fn as_str(self) -> &'static str {
        match self {
            Op::Create => "create",
            Op::Update => "update",
            Op::Delete => "delete",
        }
    }
}

/// One write an [`Overlay`] buffered.
#[derive(Debug, Clone)]
pub struct Write {
    /// What it did.
    pub op: Op,
    /// The collection's id.
    pub collection: String,
    /// The document's id.
    pub id: String,
    /// The document as it would have been stored; `None` for a delete.
    pub document: Option<Document>,
}

#[derive(Default, Clone)]
struct Contents {
    /// By collection id, then document id: the document, or `None` when
    /// it does not exist.
    documents: HashMap<String, BTreeMap<String, Option<Document>>>,
    /// The writes, in order.
    writes: Vec<Write>,
    /// The sequences given so far.
    sequences: i64,
}

/// What the [`Overlay`]s of one dry run share: the documents they
/// override and the writes they buffered.
#[derive(Default)]
pub struct Buffer {
    contents: Mutex<Contents>,
    /// A copy of the contents per open transaction.
    savepoints: Mutex<Vec<Contents>>,
}

impl std::fmt::Debug for Buffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Buffer").field("writes", &self.lock().writes.len()).finish_non_exhaustive()
    }
}

impl Buffer {
    /// An empty buffer.
    pub fn new() -> Arc<Buffer> {
        Arc::new(Buffer::default())
    }

    fn lock(&self) -> MutexGuard<'_, Contents> {
        self.contents.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn savepoints(&self) -> MutexGuard<'_, Vec<Contents>> {
        self.savepoints.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Makes reads of `collection`'s document `id` answer `document`, as
    /// the adapter stores it, or not found for `None`. Not a write.
    pub fn seed(&self, collection: &str, id: &str, document: Option<Document>) {
        self.lock().documents.entry(collection.to_owned()).or_default().insert(id.to_owned(), document);
    }

    /// The writes buffered so far, in order.
    pub fn writes(&self) -> Vec<Write> {
        self.lock().writes.clone()
    }

    /// `Some(document)` when the buffer holds the document (`None` in it:
    /// the document does not exist).
    fn held(&self, collection: &str, id: &str) -> Option<Option<Document>> {
        self.lock().documents.get(collection).and_then(|c| c.get(id)).cloned()
    }

    /// The ids the buffer holds of a collection, and its documents.
    fn of(&self, collection: &str) -> (Vec<String>, Vec<Document>) {
        let contents = self.lock();
        let Some(held) = contents.documents.get(collection) else { return (Vec::new(), Vec::new()) };
        (held.keys().cloned().collect(), held.values().flatten().cloned().collect())
    }

    fn write(&self, op: Op, collection: &str, id: &str, document: Option<Document>) {
        let mut contents = self.lock();
        contents.documents.entry(collection.to_owned()).or_default().insert(id.to_owned(), document.clone());
        contents.writes.push(Write { op, collection: collection.to_owned(), id: id.to_owned(), document });
    }

    fn next_sequence(&self) -> Value {
        let mut contents = self.lock();
        contents.sequences += 1;
        Value::from((FIRST_SEQUENCE + contents.sequences).to_string().as_str())
    }
}

/// An adapter buffering writes over `inner`. See the [module docs](self).
pub struct Overlay {
    inner: Arc<dyn Adapter>,
    buffer: Arc<Buffer>,
}

impl std::fmt::Debug for Overlay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Overlay").field("buffer", &self.buffer).finish_non_exhaustive()
    }
}

fn refused(what: &str) -> Error {
    Error::new(Kind::Database, format!("A dry run cannot {what}."))
}

/// The row the Memory adapter's filters and orders read, of a document.
fn row_of(document: &Document, mark: usize) -> Array {
    let mut row = Array::new();
    for (key, value) in document.as_array().iter() {
        let key = super::memory::store::key_text(key);
        row.set(k(&super::filter(storage::column(&key))), value.clone());
    }
    row.set(k(MARK), Value::Int(mark as i64));
    row
}

/// The queries that filter rows (`fusedFilter()`'s).
fn filters(queries: &[Query]) -> Vec<Query> {
    queries
        .iter()
        .filter(|q| {
            !matches!(
                q.method(),
                Method::Select
                    | Method::OrderAsc
                    | Method::OrderDesc
                    | Method::OrderRandom
                    | Method::Limit
                    | Method::Offset
                    | Method::CursorAfter
                    | Method::CursorBefore
            )
        })
        .cloned()
        .collect()
}

fn same_sequence(a: &Value, b: &Value) -> bool {
    crate::value::to_text(a) == crate::value::to_text(b)
}

impl Overlay {
    /// An overlay over `inner`, buffering in `buffer`.
    pub fn new(inner: Arc<dyn Adapter>, buffer: Arc<Buffer>) -> Self {
        Overlay { inner, buffer }
    }

    /// The buffer.
    pub fn buffer(&self) -> &Arc<Buffer> {
        &self.buffer
    }

    /// The document as the overlay reads it, whoever asks.
    async fn stored(&self, collection: &Collection, id: &str) -> Result<Document> {
        match self.buffer.held(collection.id(), id) {
            Some(document) => Ok(document.unwrap_or_default()),
            None => self.inner.authorization().skip(self.inner.get_document(collection, id, Vec::new(), false)).await,
        }
    }

    /// Whether the roles of the request may read a buffered document for
    /// `permission`, as the adapter under the overlay checks its rows.
    fn permitted(&self, document: &Document, permission: PermissionType) -> bool {
        let authorization = self.inner.authorization();
        if !authorization.status() {
            return true;
        }
        let roles = authorization.role_names();
        document.roles(permission).is_ok_and(|allowed| allowed.iter().any(|role| roles.contains(role)))
    }

    /// Fails ([`Kind::Unique`]) when another document holds the values
    /// `document` has under a unique index.
    async fn check_unique(&self, collection: &Collection, document: &Document) -> Result<()> {
        for index in collection.indexes()?.iter().filter(|i| i.kind == IndexType::Unique) {
            let mut queries = Vec::with_capacity(index.attributes.len());
            for attribute in &index.attributes {
                match document.get(attribute) {
                    // A row with a `NULL` under a unique index conflicts with none.
                    None | Some(Value::Null) => {
                        queries.clear();
                        break;
                    }
                    Some(value) => {
                        queries.push(Query::equal(attribute.as_str(), [crate::value::to_text(value)]));
                    }
                }
            }
            if queries.is_empty() {
                continue;
            }
            let options = Find { limit: Some(2), ..Find::default() };
            let found = self.inner.authorization().skip(self.find(collection, queries, options)).await?;
            if found.iter().any(|other| other.id() != document.id()) {
                return Err(Error::new(Kind::Unique, "Document with the requested unique attributes already exists"));
            }
        }
        Ok(())
    }
}

#[async_trait]
impl Adapter for Overlay {
    fn state(&self) -> &State {
        self.inner.state()
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn capabilities(&self) -> crate::capability::Capabilities {
        self.inner.capabilities()
    }
    fn supports(&self, capability: crate::capability::Capability) -> bool {
        self.inner.supports(capability)
    }
    fn limits(&self) -> Arc<Limits> {
        self.inner.limits()
    }
    fn casting(&self) -> Option<&dyn Casting> {
        self.inner.casting()
    }
    fn connection(&self) -> Option<&dyn Connection> {
        self.inner.connection()
    }
    fn query_builder(&self) -> Option<&dyn QueryBuilder> {
        self.inner.query_builder()
    }
    /// None: a raw statement would run on the adapter under the overlay.
    fn raw_query(&self) -> Option<&dyn RawQuery> {
        None
    }
    fn relationships(&self) -> Option<&dyn Relationships> {
        None
    }
    fn schemaless(&self) -> Option<&dyn Schemaless> {
        self.inner.schemaless()
    }
    fn spatial(&self) -> Option<&dyn Spatial> {
        self.inner.spatial()
    }
    fn timeouts(&self) -> Option<&dyn Timeouts> {
        self.inner.timeouts()
    }
    fn upserts(&self) -> Option<&dyn Upserts> {
        None
    }
    fn set_authorization(&self, authorization: Arc<crate::validator::authorization::Authorization>) {
        self.inner.set_authorization(authorization)
    }
    fn set_hostname(&self, hostname: &str) {
        self.inner.set_hostname(hostname)
    }
    fn set_shared_tables(&self, shared_tables: bool) {
        self.inner.set_shared_tables(shared_tables)
    }
    fn set_tenant(&self, tenant: Value) {
        self.inner.set_tenant(tenant)
    }
    fn tenant(&self) -> Value {
        self.inner.tenant()
    }
    fn set_tenant_per_document(&self, enabled: bool) {
        self.inner.set_tenant_per_document(enabled)
    }
    fn tenant_per_document(&self) -> bool {
        self.inner.tenant_per_document()
    }

    // ---- Transactions: savepoints of the buffer -------------------------

    async fn start_transaction(&self) -> Result<bool> {
        let copy = self.buffer.lock().clone();
        self.buffer.savepoints().push(copy);
        self.state().lock().in_transaction += 1;
        Ok(true)
    }
    async fn commit_transaction(&self) -> Result<bool> {
        if self.buffer.savepoints().pop().is_none() {
            return Ok(false);
        }
        self.state().lock().in_transaction -= 1;
        Ok(true)
    }
    async fn rollback_transaction(&self) -> Result<bool> {
        let Some(copy) = self.buffer.savepoints().pop() else { return Ok(false) };
        *self.buffer.lock() = copy;
        self.state().lock().in_transaction -= 1;
        Ok(true)
    }
    fn is_retryable(&self, _failure: &Error) -> bool {
        false
    }

    // ---- Databases, collections, attributes, indexes: read only ---------

    async fn create(&self, _name: &str) -> Result<bool> {
        Err(refused("create a database"))
    }
    async fn update(&self, _name: &str, _new: &str) -> Result<bool> {
        Err(refused("rename a database"))
    }
    async fn exists(&self, database: &str) -> Result<bool> {
        self.inner.exists(database).await
    }
    async fn collection_exists(&self, database: &str, collection: &str) -> Result<bool> {
        self.inner.collection_exists(database, collection).await
    }
    async fn list(&self) -> Result<Vec<Document>> {
        self.inner.list().await
    }
    async fn delete(&self, _name: &str) -> Result<bool> {
        Err(refused("delete a database"))
    }
    async fn create_collection(&self, _: &str, _: &[Attribute], _: &[Index]) -> Result<bool> {
        Err(refused("create a collection"))
    }
    async fn delete_collection(&self, _collection: &str) -> Result<bool> {
        Err(refused("delete a collection"))
    }
    async fn analyze_collection(&self, _collection: &str) -> Result<bool> {
        Err(refused("analyze a collection"))
    }
    async fn size_of_collection(&self, collection: &str) -> Result<i64> {
        self.inner.size_of_collection(collection).await
    }
    async fn size_of_collection_on_disk(&self, collection: &str) -> Result<i64> {
        self.inner.size_of_collection_on_disk(collection).await
    }
    async fn estimate_count(&self, collection: &str) -> Result<Option<i64>> {
        self.inner.estimate_count(collection).await
    }
    fn attribute_width(&self, collection: &Collection) -> Result<i64> {
        self.inner.attribute_width(collection)
    }
    fn count_of_attributes(&self, collection: &Collection) -> Result<i64> {
        self.inner.count_of_attributes(collection)
    }
    fn count_of_indexes(&self, collection: &Collection) -> Result<i64> {
        self.inner.count_of_indexes(collection)
    }
    async fn create_attribute(&self, _: &str, _: &Attribute) -> Result<bool> {
        Err(refused("create an attribute"))
    }
    async fn create_attributes(&self, _: &str, _: &[Attribute]) -> Result<bool> {
        Err(refused("create attributes"))
    }
    async fn update_attribute(&self, _: &str, _: &str, _: &Attribute) -> Result<bool> {
        Err(refused("update an attribute"))
    }
    async fn relax_attribute_required(&self, _: &str, _: &str) -> Result<bool> {
        Err(refused("update an attribute"))
    }
    async fn delete_attribute(&self, _: &str, _: &str) -> Result<bool> {
        Err(refused("delete an attribute"))
    }
    async fn rename_attribute(&self, _: &str, _: &str, _: &str) -> Result<bool> {
        Err(refused("rename an attribute"))
    }
    async fn schema_attributes(&self, collection: &str) -> Result<Vec<schema::Column>> {
        self.inner.schema_attributes(collection).await
    }
    async fn schema_indexes(&self, collection: &str) -> Result<Vec<schema::Index>> {
        self.inner.schema_indexes(collection).await
    }
    fn schema_index_type(&self, kind: IndexType) -> IndexType {
        self.inner.schema_index_type(kind)
    }
    fn column_type(&self, attribute: &Attribute) -> Result<Option<String>> {
        self.inner.column_type(attribute)
    }
    async fn create_index(
        &self,
        _: &str,
        _: &Index,
        _: &[(String, ColumnType)],
        _: &[(String, String)],
    ) -> Result<bool> {
        Err(refused("create an index"))
    }
    async fn delete_index(&self, _: &str, _: &str) -> Result<bool> {
        Err(refused("delete an index"))
    }
    async fn rename_index(&self, _: &str, _: &str, _: &str) -> Result<bool> {
        Err(refused("rename an index"))
    }

    // ---- Documents -------------------------------------------------------

    async fn create_document(&self, collection: &Collection, mut document: Document) -> Result<Document> {
        let id = document.id().to_owned();
        let held = self.buffer.held(collection.id(), &id);
        if matches!(held, Some(Some(_))) {
            return Err(Error::new(Kind::Duplicate, "Document already exists"));
        }
        // The row the adapter under the overlay has for the id: a duplicate, unless the buffer
        // says the document does not exist (a create replayed after it was applied), and then
        // the row's sequence is the one the document got.
        let row = self.inner.authorization().skip(self.inner.get_document(collection, &id, Vec::new(), false)).await?;
        if held.is_none() && !row.is_empty() {
            return Err(Error::new(Kind::Duplicate, "Document already exists"));
        }
        self.check_unique(collection, &document).await?;
        if document.sequence().is_none_or(|s| crate::value::to_text(s).is_empty()) {
            let sequence = row.sequence().cloned().unwrap_or_else(|| self.buffer.next_sequence());
            document.put(document::SEQUENCE, sequence);
        }
        self.buffer.write(Op::Create, collection.id(), &id, Some(document.clone()));
        Ok(document)
    }

    async fn create_documents(&self, collection: &Collection, documents: Vec<Document>) -> Result<Vec<Document>> {
        let mut created = Vec::with_capacity(documents.len());
        for document in documents {
            created.push(self.create_document(collection, document).await?);
        }
        Ok(created)
    }

    /// The buffer's document as it is: selections are not applied.
    async fn get_document(
        &self,
        collection: &Collection,
        id: &str,
        queries: Vec<Query>,
        _for_update: bool,
    ) -> Result<Document> {
        match self.buffer.held(collection.id(), id) {
            Some(document) => Ok(document.unwrap_or_default()),
            // Never for update: the row is not written, and is not locked.
            None => self.inner.get_document(collection, id, queries, false).await,
        }
    }

    async fn update_document(
        &self,
        collection: &Collection,
        id: &str,
        mut document: Document,
        _skip_permissions: bool,
    ) -> Result<Document> {
        let old = self.stored(collection, id).await?;
        if document.sequence().is_none()
            && let Some(sequence) = old.sequence()
        {
            document.put(document::SEQUENCE, sequence.clone());
        }
        self.check_unique(collection, &document).await?;
        let new_id = document.id().to_owned();
        if new_id != id {
            self.buffer.seed(collection.id(), id, None);
        }
        self.buffer.write(Op::Update, collection.id(), &new_id, Some(document.clone()));
        Ok(document)
    }

    async fn update_documents(
        &self,
        collection: &Collection,
        updates: &Document,
        documents: Vec<Document>,
        _skip_permissions: &[String],
    ) -> Result<i64> {
        let mut updated = 0;
        for document in documents {
            let mut stored = self.stored(collection, document.id()).await?;
            if stored.is_empty() {
                continue;
            }
            for (key, value) in updates.as_array().iter() {
                stored.put(super::memory::store::key_text(key), value.clone());
            }
            self.buffer.write(Op::Update, collection.id(), document.id(), Some(stored));
            updated += 1;
        }
        Ok(updated)
    }

    async fn increase_document_attribute(
        &self,
        collection: &Collection,
        id: &str,
        attribute: &str,
        value: Value,
        updated_at: &str,
        min: Option<Value>,
        max: Option<Value>,
    ) -> Result<bool> {
        let mut stored = self.stored(collection, id).await?;
        if stored.is_empty() {
            return Ok(false);
        }
        let held = stored.get(attribute).filter(|held| !matches!(held, Value::Null)).cloned();
        let current = held.clone().unwrap_or(Value::Int(0));
        // The engines' guard: the row is updated while the value it holds is within the bound
        // (which the caller already moved by the amount), or holds none and zero is within it.
        let within = |bound: &Option<Value>, above: bool| match bound {
            None => true,
            Some(bound) => {
                let Some(bound) = number(bound) else {
                    return false;
                };
                match held.as_ref().map(number) {
                    Some(Some(held)) if above => held <= bound,
                    Some(Some(held)) => held >= bound,
                    Some(None) => false,
                    None if above => bound >= 0.0,
                    None => bound <= 0.0,
                }
            }
        };
        if !within(&max, true) || !within(&min, false) {
            return Ok(false);
        }
        let sum = match (&current, &value) {
            (Value::Int(a), Value::Int(b)) => Value::Int(a.saturating_add(*b)),
            _ => Value::Float(number(&current).unwrap_or(0.0) + number(&value).unwrap_or(0.0)),
        };
        stored.put(attribute, sum);
        stored.put(document::UPDATED_AT, Value::from(updated_at));
        self.buffer.write(Op::Update, collection.id(), id, Some(stored));
        Ok(true)
    }

    async fn delete_document(&self, collection: &Collection, id: &str) -> Result<bool> {
        if self.stored(collection, id).await?.is_empty() {
            return Ok(false);
        }
        self.buffer.write(Op::Delete, collection.id(), id, None);
        Ok(true)
    }

    async fn delete_documents(
        &self,
        collection: &Collection,
        sequences: Vec<Value>,
        _permission_ids: Vec<String>,
    ) -> Result<i64> {
        let (held, buffered) = self.buffer.of(collection.id());
        let mut ids: Vec<String> = buffered
            .iter()
            .filter(|d| d.sequence().is_some_and(|s| sequences.iter().any(|wanted| same_sequence(s, wanted))))
            .map(|d| d.id().to_owned())
            .collect();
        if !sequences.is_empty() {
            let wanted: Vec<String> = sequences.iter().map(crate::value::to_text).collect();
            let options = Find { limit: Some(wanted.len() as i64), ..Find::default() };
            let rows = self
                .inner
                .authorization()
                .skip(self.inner.find(collection, vec![Query::equal("$sequence", wanted)], options))
                .await?;
            ids.extend(rows.iter().map(|d| d.id().to_owned()).filter(|id| !held.contains(id)));
        }
        for id in &ids {
            self.buffer.write(Op::Delete, collection.id(), id, None);
        }
        Ok(ids.len() as i64)
    }

    async fn find(&self, collection: &Collection, queries: Vec<Query>, options: Find) -> Result<Vec<Document>> {
        let (held, buffered) = self.buffer.of(collection.id());
        if held.is_empty() {
            return self.inner.find(collection, queries, options).await;
        }
        // Every row the page could hold once the buffer's are taken out of it.
        let page = options.limit.map(|limit| limit + options.offset.unwrap_or(0) + held.len() as i64);
        let under = Find { limit: page, offset: None, ..options.clone() };
        let mut documents: Vec<Document> = self
            .inner
            .find(collection, queries.clone(), under)
            .await?
            .into_iter()
            .filter(|d| !held.iter().any(|id| id == d.id()))
            .collect();
        let filters = filters(&queries);
        let mut rows: Vec<Array> = documents.iter().enumerate().map(|(i, d)| row_of(d, i)).collect();
        for document in buffered {
            let row = row_of(&document, documents.len());
            if self.permitted(&document, options.for_permission) && matches_all(&row, &filters)? {
                rows.push(row);
                documents.push(document);
            }
        }
        let rows = apply_ordering(rows, &options.order_attributes, &options.order_types, options.cursor_direction);
        let mut rows = apply_cursor(
            rows,
            &options.order_attributes,
            &options.order_types,
            &options.cursor,
            options.cursor_direction,
        );
        if let Some(offset) = options.offset {
            rows = slice(rows, offset, None);
        }
        if let Some(limit) = options.limit {
            rows = slice(rows, 0, Some(limit));
        }
        let mut slots: Vec<Option<Document>> = documents.into_iter().map(Some).collect();
        let mut found = Vec::with_capacity(rows.len());
        for row in &rows {
            if let Some(Value::Int(mark)) = row.get(&k(MARK))
                && let Some(document) =
                    slots.get_mut(usize::try_from(*mark).unwrap_or(usize::MAX)).and_then(Option::take)
            {
                found.push(document);
            }
        }
        if options.cursor_direction == CursorDirection::Before {
            found.reverse();
        }
        Ok(found)
    }

    async fn count(&self, collection: &Collection, queries: Vec<Query>, max: Option<i64>) -> Result<i64> {
        let (held, buffered) = self.buffer.of(collection.id());
        if held.is_empty() {
            return self.inner.count(collection, queries, max).await;
        }
        let total = self.inner.count(collection, queries.clone(), None).await?;
        let mut hidden = queries.clone();
        hidden.push(Query::equal("$id", held));
        let hidden = self.inner.count(collection, hidden, None).await?;
        let filters = filters(&queries);
        let mut added = 0;
        for document in &buffered {
            if self.permitted(document, PermissionType::Read) && matches_all(&row_of(document, 0), &filters)? {
                added += 1;
            }
        }
        let count = total - hidden + added;
        Ok(max.map_or(count, |max| count.min(max)))
    }

    async fn sum(
        &self,
        collection: &Collection,
        attribute: &str,
        queries: Vec<Query>,
        max: Option<i64>,
    ) -> Result<Value> {
        if self.buffer.of(collection.id()).0.is_empty() {
            return self.inner.sum(collection, attribute, queries, max).await;
        }
        Err(refused("sum a collection it wrote to"))
    }

    async fn get_sequences(&self, collection: &Collection, documents: Vec<Document>) -> Result<Vec<Document>> {
        let mut out = Vec::with_capacity(documents.len());
        for mut document in documents {
            match self.buffer.held(collection.id(), document.id()) {
                Some(Some(held)) => {
                    if let Some(sequence) = held.sequence() {
                        document.put(document::SEQUENCE, sequence.clone());
                    }
                    out.push(document);
                }
                Some(None) => out.push(document),
                None => out.extend(self.inner.get_sequences(collection, vec![document]).await?),
            }
        }
        Ok(out)
    }

    fn served_by_replica(&self) -> bool {
        self.inner.served_by_replica()
    }
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(i) => Some(*i as f64),
        Value::Float(f) => Some(*f),
        Value::Str(_) => crate::value::to_text(value).parse().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use utopia_cache::{Cache, Memory as MemoryCache};

    use super::*;
    use crate::adapter::memory::Memory;
    use crate::database::Database;

    async fn databases() -> (Database, Database, Arc<Buffer>) {
        let adapter: Arc<dyn Adapter> = Arc::new(Memory::new());
        let cache = || Arc::new(Cache::from_dyn(Arc::new(MemoryCache::new())));
        let live = Database::new(adapter.clone(), cache());
        live.set_database("app");
        live.create(None).await.unwrap();
        let unique = Index::new("email", IndexType::Unique, vec!["email".to_owned()], vec![], vec![], None).unwrap();
        let people = Collection::create(
            "people",
            "",
            vec![Attribute::string("name", 64), Attribute::string("email", 64), Attribute::integer("visits")],
            vec![unique],
            None,
            false,
            Default::default(),
        )
        .unwrap();
        live.create_collection(people).await.unwrap();
        for (id, name) in [("ada", "Ada"), ("bob", "Bob"), ("cy", "Cy")] {
            let mut person = Document::default();
            person.put("$id", Value::from(id)).put("name", Value::from(name));
            person.put("email", Value::from(format!("{id}@example.com").as_str()));
            live.authorization().skip(live.create_document("people", person)).await.unwrap();
        }
        let buffer = Buffer::new();
        let dry = Database::new(Arc::new(Overlay::new(adapter, buffer.clone())), cache());
        dry.set_database("app");
        (live, dry, buffer)
    }

    async fn names(db: &Database, queries: Vec<Query>) -> Vec<String> {
        let found = db.authorization().skip(db.find("people", queries, PermissionType::Read)).await.unwrap();
        found.iter().map(|d| crate::value::to_text(d.get("name").unwrap())).collect()
    }

    #[utopia_async::test]
    async fn writes_are_buffered_and_read_back_and_the_adapter_under_it_keeps_its_rows() {
        let (live, dry, buffer) = databases().await;
        let before = names(&live, vec![]).await;

        let skip = dry.authorization();
        let mut updates = Document::default();
        updates.put("name", Value::from("Countess"));
        let updated = skip.skip(dry.update_document("people", "ada", updates)).await.unwrap();
        assert_eq!(updated.get("name"), Some(&Value::from("Countess")));
        let mut dan = Document::default();
        dan.put("$id", Value::from("dan")).put("name", Value::from("Dan")).put("email", Value::from("dan@example.com"));
        skip.skip(dry.create_document("people", dan)).await.unwrap();
        assert!(skip.skip(dry.delete_document("people", "bob")).await.unwrap());

        assert_eq!(names(&dry, vec![]).await, ["Countess", "Cy", "Dan"]);
        assert_eq!(names(&dry, vec![Query::order_desc("name", None)]).await, ["Dan", "Cy", "Countess"]);
        assert_eq!(names(&dry, vec![Query::equal("name", ["Bob"])]).await, Vec::<String>::new());
        assert_eq!(names(&dry, vec![Query::equal("name", ["Dan"])]).await, ["Dan"]);
        assert_eq!(names(&dry, vec![Query::limit(1), Query::offset(1)]).await, ["Cy"]);
        assert_eq!(skip.skip(dry.count("people", vec![], None)).await.unwrap(), 3);
        assert!(skip.skip(dry.get_document("people", "bob", vec![], false)).await.unwrap().is_empty());

        let writes: Vec<(Op, String)> = buffer.writes().into_iter().map(|w| (w.op, w.id)).collect();
        assert_eq!(
            writes,
            [(Op::Update, "ada".to_owned()), (Op::Create, "dan".to_owned()), (Op::Delete, "bob".to_owned())]
        );
        assert_eq!(names(&live, vec![]).await, before, "the dry run wrote to the adapter under it");
    }

    #[utopia_async::test]
    async fn a_counter_moves_within_its_bounds_as_on_the_engines() {
        let (live, dry, buffer) = databases().await;
        let skip = dry.authorization();
        let visits = |by: i64, max: i64| {
            dry.increase_document_attribute("people", "ada", "visits", Value::Int(by), Some(Value::Int(max)))
        };
        // A counter that holds nothing counts from zero.
        assert_eq!(skip.skip(visits(2, 3)).await.unwrap().get("visits"), Some(&Value::Int(2)));
        assert!(skip.skip(visits(2, 3)).await.unwrap_err().is_a(crate::error::Kind::Limit));
        assert_eq!(skip.skip(visits(1, 3)).await.unwrap().get("visits"), Some(&Value::Int(3)));
        let leave =
            |by: i64| dry.decrease_document_attribute("people", "ada", "visits", Value::Int(by), Some(Value::Int(0)));
        assert_eq!(skip.skip(leave(3)).await.unwrap().get("visits"), Some(&Value::Int(0)));
        assert!(skip.skip(leave(1)).await.unwrap_err().is_a(crate::error::Kind::Limit));

        assert_eq!(buffer.writes().len(), 3);
        let ada = live.authorization().skip(live.get_document("people", "ada", vec![], false)).await.unwrap();
        assert!(matches!(ada.get("visits"), None | Some(Value::Null)), "the dry run wrote to the adapter under it");
    }

    #[utopia_async::test]
    async fn a_seeded_document_is_read_as_it_was_and_an_absent_one_is_not_found() {
        let (live, dry, buffer) = databases().await;
        let skip = dry.authorization();
        // The row as it was before a write the adapter under the overlay already has.
        let collection = live.get_collection("people").await.unwrap();
        let before = live.adapter().get_document(&collection, "ada", Vec::new(), false).await.unwrap();
        let mut updates = Document::default();
        updates.put("name", Value::from("Changed"));
        live.authorization().skip(live.update_document("people", "ada", updates)).await.unwrap();
        live.authorization().skip(live.delete_document("people", "bob")).await.unwrap();
        let bob = {
            let mut bob = before.clone();
            bob.put("$id", Value::from("bob")).put("name", Value::from("Bob")).put("email", Value::from("b@b.io"));
            bob.put("$sequence", Value::from("2"));
            bob
        };

        buffer.seed("people", "ada", Some(before));
        buffer.seed("people", "bob", Some(bob));
        buffer.seed("people", "cy", None);
        assert_eq!(names(&dry, vec![]).await, ["Ada", "Bob"]);
        assert!(skip.skip(dry.get_document("people", "cy", vec![], false)).await.unwrap().is_empty());
        assert!(buffer.writes().is_empty(), "a seed is not a write");

        // A create replayed after it was applied takes the sequence of the row it became.
        let stored = live.authorization().skip(live.get_document("people", "cy", vec![], false)).await.unwrap();
        let mut cy = Document::default();
        cy.put("$id", Value::from("cy")).put("name", Value::from("Cy")).put("email", Value::from("cy@example.com"));
        let created = skip.skip(dry.create_document("people", cy)).await.unwrap();
        assert_eq!(created.sequence().map(crate::value::to_text), stored.sequence().map(crate::value::to_text));
    }

    #[utopia_async::test]
    async fn duplicates_and_unique_indexes_are_checked_against_both() {
        let (_live, dry, _buffer) = databases().await;
        let skip = dry.authorization();
        let person = |id: &str, email: &str| {
            let mut person = Document::default();
            person.put("$id", Value::from(id)).put("name", Value::from(id)).put("email", Value::from(email));
            person
        };
        let duplicate = skip.skip(dry.create_document("people", person("ada", "new@example.com"))).await.unwrap_err();
        assert!(duplicate.is_a(Kind::Duplicate), "{duplicate:?}");
        let taken = skip.skip(dry.create_document("people", person("eve", "bob@example.com"))).await.unwrap_err();
        assert!(taken.is_a(Kind::Duplicate), "{taken:?}");
        skip.skip(dry.create_document("people", person("eve", "eve@example.com"))).await.unwrap();
        let taken = skip.skip(dry.create_document("people", person("fay", "eve@example.com"))).await.unwrap_err();
        assert!(taken.is_a(Kind::Duplicate), "{taken:?}");
        // A deleted document frees its values.
        skip.skip(dry.delete_document("people", "bob")).await.unwrap();
        skip.skip(dry.create_document("people", person("fay", "bob@example.com"))).await.unwrap();
    }

    #[utopia_async::test]
    async fn a_failed_transaction_leaves_no_write() {
        let (_live, dry, buffer) = databases().await;
        let skip = dry.authorization();
        let failed: Result<()> = skip
            .skip(dry.with_transaction(|| async {
                dry.delete_document("people", "ada").await?;
                Err(Error::new(Kind::Database, "no"))
            }))
            .await;
        assert!(failed.is_err());
        assert!(buffer.writes().is_empty());
        assert_eq!(names(&dry, vec![]).await, ["Ada", "Bob", "Cy"]);
    }

    #[utopia_async::test]
    async fn schema_changes_are_refused() {
        let (_live, dry, _buffer) = databases().await;
        assert!(dry.delete_collection("people").await.is_err());
        assert!(dry.adapter().raw_query().is_none());
    }
}
