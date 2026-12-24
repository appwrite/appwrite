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
//! * Operators: applied to the document as the overlay reads it, by the
//!   Memory adapter's rules, with a modulo that keeps fractions and a
//!   fraction rounded for an integer attribute as the engines' columns
//!   round it. A date set to now is the dry run's now, not the engine's.
//!   Array items compare exactly, where MySQL's collation ignores case.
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
//!   changes, raw statements and relationships are refused.
//! * Upserts: when the adapter under it has them. A new document is
//!   created and a stored one updated, by the rules above.
//! * Tenants: a buffer holds the documents of one tenant. Over shared
//!   tables it belongs to the tenant of its first read or write, and a
//!   read or write under another tenant is refused.
//! * Selections: over a collection the buffer holds documents of, the
//!   adapter under it is read without them and they are applied last, by
//!   the Memory adapter's rule (the selected attributes and every
//!   internal one).
//! * Ids: compared as written. A rename that changes only the case of an
//!   id the adapter under it resolves either way keeps both spellings.
//!
//! Rust only.

use std::any::Any;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard};

use async_trait::async_trait;
use utopia_query::schema::{ColumnType, IndexType};
use utopia_query::{CursorDirection, Method};

use super::memory::documents::selections;
use super::memory::operators::apply_operator;
use super::memory::query::{apply_cursor, apply_ordering, matches_all, slice};
use super::memory::store::{k, key_text};
use super::{
    Adapter, Casting, Connection, Find, Limits, QueryBuilder, RawQuery, Relationships, Schemaless, Spatial, State,
    Timeouts, Upserts,
};
use crate::attribute::Attribute;
use crate::capability::Capability;
use crate::change::Change;
use crate::collection::Collection;
use crate::document::{self, Document};
use crate::error::{Error, Kind, Result};
use crate::index::Index;
use crate::operator::{Operator, OperatorType};
use crate::permission::PermissionType;
use crate::query::Query;
use crate::schema;
use crate::storage;
use crate::validator::big_int::{BigInt, Operand};
use crate::value::{Array, Value, as_operator};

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
    /// By collection id: another spelling of a document id, to the id the
    /// buffer holds the document under.
    aliases: HashMap<String, HashMap<String, String>>,
    /// The writes, in order.
    writes: Vec<Write>,
    /// The sequences given so far.
    sequences: i64,
}

impl Contents {
    /// The id the buffer holds `id`'s document under.
    fn key<'a>(&'a self, collection: &str, id: &'a str) -> &'a str {
        self.aliases.get(collection).and_then(|aliases| aliases.get(id)).map_or(id, String::as_str)
    }
}

/// What the [`Overlay`]s of one dry run share: the documents they
/// override and the writes they buffered.
#[derive(Default)]
pub struct Buffer {
    contents: Mutex<Contents>,
    /// A copy of the contents per open transaction.
    savepoints: Mutex<Vec<Contents>>,
    /// The tenant the buffer belongs to, once shared tables gave it one.
    tenant: Mutex<Option<String>>,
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
        let mut contents = self.lock();
        let id = contents.key(collection, id).to_owned();
        contents.documents.entry(collection.to_owned()).or_default().insert(id, document);
    }

    /// Makes `alias` another spelling of `id` in `collection`.
    fn alias(&self, collection: &str, alias: &str, id: &str) {
        let mut contents = self.lock();
        let id = contents.key(collection, id).to_owned();
        if alias != id {
            contents.aliases.entry(collection.to_owned()).or_default().insert(alias.to_owned(), id);
        }
    }

    /// Whether the buffer is `tenant`'s: it becomes the first tenant's.
    fn belongs_to(&self, tenant: &str) -> bool {
        let mut held = self.tenant.lock().unwrap_or_else(|e| e.into_inner());
        held.get_or_insert_with(|| tenant.to_owned()) == tenant
    }

    /// The writes buffered so far, in order.
    pub fn writes(&self) -> Vec<Write> {
        self.lock().writes.clone()
    }

    /// `Some(document)` when the buffer holds the document (`None` in it:
    /// the document does not exist).
    fn held(&self, collection: &str, id: &str) -> Option<Option<Document>> {
        let contents = self.lock();
        contents.documents.get(collection).and_then(|c| c.get(contents.key(collection, id))).cloned()
    }

    /// The ids the buffer holds of a collection, in every spelling, and
    /// its documents.
    fn of(&self, collection: &str) -> (Vec<String>, Vec<Document>) {
        let contents = self.lock();
        let Some(held) = contents.documents.get(collection) else { return (Vec::new(), Vec::new()) };
        let aliases = contents.aliases.get(collection).into_iter().flat_map(|aliases| aliases.keys());
        (held.keys().chain(aliases).cloned().collect(), held.values().flatten().cloned().collect())
    }

    fn write(&self, op: Op, collection: &str, id: &str, document: Option<Document>) {
        let mut contents = self.lock();
        let key = contents.key(collection, id).to_owned();
        contents.documents.entry(collection.to_owned()).or_default().insert(key, document.clone());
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
fn row_of(collection: &Collection, document: &Document, mark: usize) -> Result<Array> {
    let attributes = collection.attributes()?;
    let mut row = Array::new();
    for (key, value) in document.as_array().iter() {
        let key = super::memory::store::key_text(key);
        // A seeded document holds a boolean as its driver gives it, `"0"` or `0`, which the
        // engine matches with `false` and the Memory adapter's rules do not.
        let boolean = || attributes.iter().any(|a| a.key == key && a.kind == ColumnType::Boolean && !a.array);
        let value = match value {
            Value::Str(_) | Value::Int(_) if boolean() => Value::Bool(value.truthy()),
            value => value.clone(),
        };
        row.set(k(&super::filter(storage::column(&key))), value);
    }
    row.set(k(MARK), Value::Int(mark as i64));
    Ok(row)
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

/// `document` with the selected attributes and every internal one (`$...`,
/// `_...`), as the Memory adapter projects a row; as it is without a
/// selection or under `*`.
fn project(document: Document, selections: &[Vec<u8>]) -> Document {
    if selections.is_empty() || selections.iter().any(|selected| selected == b"*") {
        return document;
    }
    let mut projected = Document::default();
    for (key, value) in document.as_array().iter() {
        let key = super::memory::store::key_text(key);
        if key.starts_with('$') || key.starts_with('_') || selections.iter().any(|s| s.as_slice() == key.as_bytes()) {
            projected.put(key, value.clone());
        }
    }
    projected
}

/// The value `operator` makes of the attribute `key` of `stored`, as its
/// column would hold it.
fn operated(collection: &Collection, stored: &Document, key: &str, operator: &Operator) -> Result<Value> {
    let current = stored.get(key).unwrap_or(&Value::Null);
    let divisor = operator.value().map_or(1.0, |value| value.to_double());
    // Memory takes the modulo of whole numbers only, as PHP's does.
    let base = current.to_double();
    let fraction = base.fract() != 0.0 || divisor.fract() != 0.0;
    let value = if operator.method() == OperatorType::Modulo && fraction && divisor != 0.0 {
        Value::Float(base % divisor)
    } else {
        apply_operator(current, operator)?
    };
    let whole = collection.attributes()?.iter().any(|attribute| {
        attribute.key == key && matches!(attribute.kind, ColumnType::Integer | ColumnType::BigInteger)
    });
    Ok(match value {
        Value::Float(number) if whole && number.is_finite() => Value::Int(number.round() as i64),
        value => value,
    })
}

fn counter_operand(value: &Value) -> Result<Operand<'_>> {
    Operand::from_value(value).ok_or_else(|| Error::type_error("Value must be numeric."))
}

fn sum(a: &Value, b: &Value) -> Value {
    match (a, b) {
        (Value::Int(a), Value::Int(b)) => Value::Int(a.saturating_add(*b)),
        _ => Value::Float(number(a).unwrap_or(0.0) + number(b).unwrap_or(0.0)),
    }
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

    /// Fails when shared tables serve another tenant than the buffer's.
    fn scope(&self) -> Result<()> {
        if self.inner.shared_tables() && !self.buffer.belongs_to(&crate::value::to_text(&self.inner.tenant())) {
            return Err(refused("serve two tenants from one buffer"));
        }
        Ok(())
    }

    /// Buffers the stored document with `document` put over it and the fields
    /// named in `removed` taken out.
    async fn update(
        &self,
        collection: &Collection,
        id: &str,
        mut document: Document,
        removed: &[String],
    ) -> Result<Document> {
        self.scope()?;
        let old = self.stored(collection, id).await?;
        let changes: Vec<(String, Value)> =
            document.as_array().iter().map(|(key, value)| (key_text(key), value.clone())).collect();
        for (key, value) in changes {
            if let Some(operator) = as_operator(&value) {
                document.put(key.as_str(), operated(collection, &old, &key, operator)?);
            }
        }
        if document.sequence().is_none()
            && let Some(sequence) = old.sequence()
        {
            document.put(document::SEQUENCE, sequence.clone());
        }
        self.check_unique(collection, &document).await?;
        // A field the update leaves out keeps its value, as in an `UPDATE`.
        let mut row = old.clone();
        for (key, value) in document.as_array().iter() {
            row.put(key_text(key), value.clone());
        }
        for key in removed {
            row.remove(key);
        }
        let new_id = document.id().to_owned();
        if new_id != id {
            let target = self.stored(collection, &new_id).await?;
            let same = !target.is_empty()
                && matches!((target.sequence(), old.sequence()), (Some(a), Some(b)) if same_sequence(a, b));
            if same {
                // The adapter under the overlay resolves both spellings to the one row.
                self.buffer.write(Op::Update, collection.id(), id, Some(row));
                self.buffer.alias(collection.id(), &new_id, id);
                return Ok(document);
            }
            if !target.is_empty() {
                return Err(Error::new(Kind::Duplicate, "Document already exists"));
            }
            self.buffer.seed(collection.id(), id, None);
        }
        self.buffer.write(Op::Update, collection.id(), &new_id, Some(row));
        Ok(document)
    }

    /// Buffers the create of `document`, unless `ignoreDuplicates()` skips it as the engines do:
    /// whether it was created, and the document with its sequence.
    async fn insert(&self, collection: &Collection, mut document: Document) -> Result<(bool, Document)> {
        self.scope()?;
        let ignoring = self.state().ignoring_duplicates().get();
        let id = document.id().to_owned();
        let held = self.buffer.held(collection.id(), &id);
        // The row the adapter under the overlay has for the id: a duplicate, unless the buffer
        // says the document does not exist (a create replayed after it was applied), and then
        // the row's sequence is the one the document got.
        let row = self.inner.authorization().skip(self.inner.get_document(collection, &id, Vec::new(), false)).await?;
        let existing = match &held {
            Some(existing) => existing.as_ref(),
            None => Some(&row).filter(|row| !row.is_empty()),
        };
        if let Some(existing) = existing {
            if !ignoring {
                return Err(Error::new(Kind::Duplicate, "Document already exists"));
            }
            if let Some(sequence) = existing.sequence() {
                document.put(document::SEQUENCE, sequence.clone());
            }
            return Ok((false, document));
        }
        if let Err(error) = self.check_unique(collection, &document).await {
            if ignoring && (error.is_a(Kind::Duplicate) || error.is_a(Kind::Unique)) {
                return Ok((false, document));
            }
            return Err(error);
        }
        if document.sequence().is_none_or(|s| crate::value::to_text(s).is_empty()) {
            let sequence = row.sequence().cloned().unwrap_or_else(|| self.buffer.next_sequence());
            document.put(document::SEQUENCE, sequence);
        }
        self.buffer.write(Op::Create, collection.id(), &id, Some(document.clone()));
        Ok((true, document))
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
            let same = |other: &Document| {
                other.id() == document.id()
                    || matches!((other.sequence(), document.sequence()), (Some(a), Some(b)) if same_sequence(a, b))
            };
            if found.iter().any(|other| !same(other)) {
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
    fn pool_name(&self) -> Option<&str> {
        self.inner.pool_name()
    }
    fn capabilities(&self) -> crate::capability::Capabilities {
        self.inner.capabilities()
    }
    fn supports(&self, capability: Capability) -> bool {
        self.inner.supports(capability)
    }
    /// Each dry run reads its own buffer first, over a cache other runs use too.
    fn shares_reads(&self) -> bool {
        false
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
        self.inner.upserts().is_some().then_some(self as &dyn Upserts)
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
    async fn shared_indexes(&self, collection: &str, owner: &Value) -> Result<Vec<String>> {
        self.inner.shared_indexes(collection, owner).await
    }

    async fn create_document(&self, collection: &Collection, document: Document) -> Result<Document> {
        Ok(self.insert(collection, document).await?.1)
    }

    async fn create_documents(&self, collection: &Collection, documents: Vec<Document>) -> Result<Vec<Document>> {
        let mut created = Vec::with_capacity(documents.len());
        for document in documents {
            if let (true, document) = self.insert(collection, document).await? {
                created.push(document);
            }
        }
        Ok(created)
    }

    async fn get_document(
        &self,
        collection: &Collection,
        id: &str,
        queries: Vec<Query>,
        _for_update: bool,
    ) -> Result<Document> {
        self.scope()?;
        match self.buffer.held(collection.id(), id) {
            Some(document) => Ok(project(document.unwrap_or_default(), &selections(&queries))),
            // Never for update: the row is not written, and is not locked.
            None => self.inner.get_document(collection, id, queries, false).await,
        }
    }

    async fn update_document(
        &self,
        collection: &Collection,
        id: &str,
        document: Document,
        _skip_permissions: bool,
    ) -> Result<Document> {
        self.update(collection, id, document, &[]).await
    }

    async fn update_documents(
        &self,
        collection: &Collection,
        updates: &Document,
        documents: Vec<Document>,
        _skip_permissions: &[String],
    ) -> Result<i64> {
        self.scope()?;
        let mut updated = 0;
        for document in documents {
            let mut stored = self.stored(collection, document.id()).await?;
            if stored.is_empty() {
                continue;
            }
            for (key, value) in updates.as_array().iter() {
                let key = key_text(key);
                let value = match as_operator(value) {
                    Some(operator) => operated(collection, &stored, &key, operator)?,
                    None => value.clone(),
                };
                stored.put(key, value);
            }
            self.check_unique(collection, &stored).await?;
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
        self.scope()?;
        let mut stored = self.stored(collection, id).await?;
        if stored.is_empty() {
            return Ok(false);
        }
        let current = stored.get(attribute).filter(|v| !matches!(v, Value::Null)).unwrap_or(&Value::Int(0));
        // Replay can seed the raw SQL integer as text. Keep both the guard and
        // the stored sum exact, including values above the precision of f64.
        let integer = collection.attributes()?.iter().any(|a| a.key == attribute && a.is_integer());
        let next = if integer {
            let current = counter_operand(current)?;
            if let Some(max) = &max
                && BigInt::compare(current, counter_operand(max)?)?.is_gt()
            {
                return Ok(false);
            }
            if let Some(min) = &min
                && BigInt::compare(current, counter_operand(min)?)?.is_lt()
            {
                return Ok(false);
            }
            Value::from(BigInt::add(current, counter_operand(&value)?)?)
        } else {
            let within = |bound: &Value, above: bool| match (number(current), number(bound)) {
                (Some(n), Some(limit)) => {
                    if above {
                        n <= limit
                    } else {
                        n >= limit
                    }
                }
                _ => false,
            };
            if max.as_ref().is_some_and(|b| !within(b, true)) || min.as_ref().is_some_and(|b| !within(b, false)) {
                return Ok(false);
            }
            sum(current, &value)
        };
        stored.put(attribute, next);
        stored.put(document::UPDATED_AT, Value::from(updated_at));
        self.buffer.write(Op::Update, collection.id(), id, Some(stored));
        Ok(true)
    }

    async fn delete_document(&self, collection: &Collection, id: &str) -> Result<bool> {
        self.scope()?;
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
        self.scope()?;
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
        self.scope()?;
        // Never for update: the rows are not written, and are not locked.
        let options = Find { for_update: false, ..options };
        let (held, buffered) = self.buffer.of(collection.id());
        if held.is_empty() {
            return self.inner.find(collection, queries, options).await;
        }
        // Whole rows, so that the filters and orders below read what they name.
        let selections = selections(&queries);
        let queries: Vec<Query> = queries.into_iter().filter(|q| q.method() != Method::Select).collect();
        // Every row the page could hold once the buffer's are taken out of it.
        let page = options
            .limit
            .map(|limit| limit.saturating_add(options.offset.unwrap_or(0)).saturating_add(held.len() as i64));
        let under = Find { limit: page, offset: None, ..options.clone() };
        let mut documents: Vec<Document> = self
            .inner
            .find(collection, queries.clone(), under)
            .await?
            .into_iter()
            .filter(|d| !held.iter().any(|id| id == d.id()))
            .collect();
        let filters = filters(&queries);
        let mut rows =
            documents.iter().enumerate().map(|(i, d)| row_of(collection, d, i)).collect::<Result<Vec<Array>>>()?;
        for document in buffered {
            let row = row_of(collection, &document, documents.len())?;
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
                found.push(project(document, &selections));
            }
        }
        if options.cursor_direction == CursorDirection::Before {
            found.reverse();
        }
        Ok(found)
    }

    async fn count(&self, collection: &Collection, queries: Vec<Query>, max: Option<i64>) -> Result<i64> {
        self.scope()?;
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
            if self.permitted(document, PermissionType::Read)
                && matches_all(&row_of(collection, document, 0)?, &filters)?
            {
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
        self.scope()?;
        if self.buffer.of(collection.id()).0.is_empty() {
            return self.inner.sum(collection, attribute, queries, max).await;
        }
        Err(refused("sum a collection it wrote to"))
    }

    async fn get_sequences(&self, collection: &Collection, documents: Vec<Document>) -> Result<Vec<Document>> {
        self.scope()?;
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

    fn locks_rows(&self) -> bool {
        self.inner.locks_rows()
    }

    fn engine_name(&self) -> &'static str {
        self.inner.engine_name()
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

#[async_trait]
impl Upserts for Overlay {
    async fn upsert_document(&self, collection: &Collection, change: Change) -> Result<Document> {
        let mut documents = self.upsert_documents(collection, vec![change], None).await?;
        Ok(documents.remove(0))
    }

    async fn upsert_documents(
        &self,
        collection: &Collection,
        changes: Vec<Change>,
        increase: Option<&str>,
    ) -> Result<Vec<Document>> {
        self.scope()?;
        let mut upserted = Vec::with_capacity(changes.len());
        for change in changes {
            let document = change.new;
            let stored = self.stored(collection, document.id()).await?;
            let mut row = document.clone();
            if stored.is_empty() {
                // An operator of a new document is applied to its attribute's default.
                for attribute in collection.attributes()? {
                    if let Some(operator) = document.get(&attribute.key).and_then(as_operator) {
                        let mut defaults = Document::default();
                        defaults.put(attribute.key.as_str(), attribute.default.clone());
                        row.put(attribute.key.as_str(), operated(collection, &defaults, &attribute.key, operator)?);
                    }
                }
                self.insert(collection, row).await?;
            } else {
                if let Some(attribute) = increase.filter(|attribute| !attribute.is_empty()) {
                    // As in SQL, nothing plus a number is nothing.
                    let total = match (stored.get(attribute), document.get(attribute)) {
                        (None | Some(Value::Null), _) | (_, None | Some(Value::Null)) => Value::Null,
                        (Some(held), Some(added)) => sum(held, added),
                    };
                    row = Document::default();
                    row.put(attribute, total);
                    row.put(document::UPDATED_AT, document.get_or(document::UPDATED_AT, &Value::Null).clone());
                }
                // A stored document keeps its id, sequence and creation date.
                for key in [document::ID, document::SEQUENCE, document::CREATED_AT] {
                    row.put(key, stored.get_or(key, &Value::Null).clone());
                }
                // Without declared attributes, an upsert drops the fields it leaves out.
                let mut removed = Vec::new();
                if !self.supports(Capability::DefinedAttributes) {
                    removed.extend(stored.attributes().keys().map(key_text).filter(|key| !document.has(key)));
                }
                self.update(collection, stored.id(), row, &removed).await?;
                if document.id() != stored.id() {
                    self.buffer.alias(collection.id(), document.id(), stored.id());
                }
            }
            upserted.push(document);
        }
        Ok(upserted)
    }
}

#[cfg(test)]
mod tests {
    use utopia_cache::{Cache, Memory as MemoryCache};

    use super::*;
    use crate::adapter::memory::Memory;
    use crate::database::Database;
    use crate::database::testing_memory::Tweaked;

    async fn databases() -> (Database, Database, Arc<Buffer>) {
        databases_over(Arc::new(Memory::new())).await
    }

    async fn databases_over(adapter: Arc<dyn Adapter>) -> (Database, Database, Arc<Buffer>) {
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

    /// An unbounded read (`Query::limit(i64::MAX)`, as the relationships hook reads a junction
    /// or the children a delete acts on) of a collection the buffer holds documents of.
    #[utopia_async::test]
    async fn an_unbounded_read_of_a_buffered_collection_is_served() {
        let (_, dry, _) = databases().await;
        let skip = dry.authorization();
        assert!(skip.skip(dry.delete_document("people", "bob")).await.unwrap());
        assert_eq!(names(&dry, vec![Query::limit(i64::MAX)]).await, ["Ada", "Cy"]);
        assert_eq!(names(&dry, vec![Query::limit(i64::MAX), Query::offset(1)]).await, ["Cy"]);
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

        // An operator of a bulk update is applied to each row's own value.
        assert_eq!(skip.skip(visits(5, 9)).await.unwrap().get("visits"), Some(&Value::Int(5)));
        let mut updates = Document::default();
        updates.put("visits", Value::from(Operator::increment(2, None)));
        let queries = vec![Query::equal("$id", ["ada", "bob"])];
        assert_eq!(skip.skip(dry.update_documents("people", updates, queries, 10, None)).await.unwrap(), 2);
        for (id, visits) in [("ada", 7), ("bob", 2)] {
            let person = skip.skip(dry.get_document("people", id, vec![], false)).await.unwrap();
            assert_eq!(person.get("visits"), Some(&Value::Int(visits)), "{id}");
            let written = buffer.writes().into_iter().rfind(|write| write.id == id).unwrap();
            assert_eq!(written.document.unwrap().get("visits"), Some(&Value::Int(visits)), "{id}");
        }

        // An upsert that increases adds to the stored value, and to nothing gives nothing.
        let collection = dry.get_collection("people").await.unwrap();
        let overlay = Overlay::new(live.adapter().clone(), buffer.clone());
        for (id, visits) in [("ada", Value::Int(10)), ("cy", Value::Null)] {
            let old = overlay.get_document(&collection, id, vec![], false).await.unwrap();
            assert!(!old.is_empty(), "{id}");
            let mut new = old.clone();
            new.put("visits", Value::Int(3));
            overlay.upsert_documents(&collection, vec![Change::new(old, new)], Some("visits")).await.unwrap();
            let person = overlay.get_document(&collection, id, vec![], false).await.unwrap();
            assert_eq!(person.get("visits").unwrap_or(&Value::Null), &visits, "{id}");
        }
        // A text seed must produce an integer in the write buffer itself.
        let mut seed = overlay.get_document(&collection, "ada", vec![], false).await.unwrap();
        seed.put("visits", Value::from("41"));
        buffer.seed("people", "ada", Some(seed));
        skip.skip(visits(1, 42)).await.unwrap();
        let written = buffer.writes().pop().unwrap().document.unwrap();
        assert!(matches!(written.get("visits"), Some(Value::Int(42))));
        let ada = live.authorization().skip(live.get_document("people", "ada", vec![], false)).await.unwrap();
        assert!(matches!(ada.get("visits"), None | Some(Value::Null)), "the dry run wrote to the adapter under it");
    }

    #[cfg(feature = "sqlite")]
    #[utopia_async::test]
    async fn an_upsert_locks_no_row_of_the_adapter_under_it() {
        use crate::adapter::sql::driver::Config;
        use crate::adapter::sql::{Engine, Sql};
        let sqlite = Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap();
        let spy = crate::database::spy::Spy::new(Arc::new(sqlite));
        let (_live, dry, _buffer) = databases_over(spy.clone()).await;
        let locked = Arc::new(Mutex::new(Vec::new()));
        let recorded = locked.clone();
        spy.intercept(move |seen| {
            if seen.method == "find" && seen.for_update {
                recorded.lock().unwrap().push(seen.method.to_owned());
            }
            Ok(())
        });
        let skip = dry.authorization();
        for (id, name) in [("ada", "Countess"), ("bob", "Robert")] {
            let mut person = Document::default();
            person.put("$id", Value::from(id)).put("name", Value::from(name));
            person.put("email", Value::from(format!("{id}@example.com").as_str()));
            let upserted = skip.skip(dry.upsert_document("people", person)).await.unwrap();
            assert_eq!(upserted.get("name"), Some(&Value::from(name)));
        }
        assert!(spy.count("find") > 0, "the upserts read the adapter under the overlay");
        assert!(locked.lock().unwrap().is_empty(), "a dry run locked rows of the adapter under it");
    }

    #[utopia_async::test]
    async fn an_upsert_drops_what_it_leaves_out_only_without_declared_attributes() {
        for declared in [true, false] {
            let adapter = Tweaked::new();
            adapter.set_supports(Capability::DefinedAttributes, declared);
            let (live, dry, buffer) = databases_over(Arc::new(adapter)).await;
            let collection = dry.get_collection("people").await.unwrap();
            let overlay = Overlay::new(live.adapter().clone(), buffer);
            let old = overlay.get_document(&collection, "ada", vec![], false).await.unwrap();
            assert_eq!(old.get("name"), Some(&Value::from("Ada")));
            let mut new = old.clone();
            new.remove("name");
            overlay.upsert_documents(&collection, vec![Change::new(old, new)], None).await.unwrap();
            let person = overlay.get_document(&collection, "ada", vec![], false).await.unwrap();
            assert_eq!(person.has("name"), declared);
            assert_eq!(person.get("email"), Some(&Value::from("ada@example.com")));
        }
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

    fn person(id: &str, email: &str) -> Document {
        let mut person = Document::default();
        person.put("$id", Value::from(id)).put("name", Value::from(id)).put("email", Value::from(email));
        person
    }

    #[utopia_async::test]
    async fn selections_are_applied_after_the_filters_and_orders() {
        let (_live, dry, _buffer) = databases().await;
        let skip = dry.authorization();
        skip.skip(dry.create_document("people", person("dan", "a@example.com"))).await.unwrap();
        let collection = dry.get_collection("people").await.unwrap();

        let queries = vec![Query::select(["name"]), Query::equal("email", ["bob@example.com", "a@example.com"])];
        let options = Find { order_attributes: vec!["email".to_owned()], ..Find::default() };
        let found = skip.skip(dry.adapter().find(&collection, queries, options)).await.unwrap();
        let ids: Vec<&str> = found.iter().map(Document::id).collect();
        assert_eq!(ids, ["dan", "bob"]);
        assert!(found.iter().all(|d| d.get("email").is_none() && d.get("name").is_some()), "{found:?}");

        let dan = dry.adapter().get_document(&collection, "dan", vec![Query::select(["name"])], false).await.unwrap();
        assert!(dan.get("email").is_none() && dan.get("name").is_some(), "{dan:?}");
    }

    #[utopia_async::test]
    async fn an_update_cannot_take_the_id_or_the_unique_values_of_another_document() {
        let (_live, dry, buffer) = databases().await;
        let collection = dry.get_collection("people").await.unwrap();
        let adapter = dry.adapter();
        let ada = adapter.get_document(&collection, "ada", Vec::new(), false).await.unwrap();

        let mut renamed = ada.clone();
        renamed.put("$id", Value::from("bob"));
        let taken = adapter.update_document(&collection, "ada", renamed, true).await.unwrap_err();
        assert!(taken.is_a(Kind::Duplicate), "{taken:?}");

        let mut updates = Document::default();
        updates.put("email", Value::from("bob@example.com"));
        let taken = adapter.update_documents(&collection, &updates, vec![ada], &[]).await.unwrap_err();
        assert!(taken.is_a(Kind::Unique), "{taken:?}");
        assert!(buffer.writes().is_empty());
    }

    #[utopia_async::test]
    async fn ignored_duplicates_are_skipped_with_the_sequence_they_have() {
        let (live, dry, buffer) = databases().await;
        let collection = dry.get_collection("people").await.unwrap();
        let adapter = dry.adapter();
        let stored = live.authorization().skip(live.get_document("people", "ada", vec![], false)).await.unwrap();

        let batch = vec![person("ada", "new@example.com"), person("eve", "bob@example.com"), person("fay", "f@f.io")];
        let created = adapter
            .state()
            .ignoring_duplicates()
            .with(true, adapter.create_documents(&collection, batch))
            .await
            .unwrap();
        let ids: Vec<&str> = created.iter().map(Document::id).collect();
        assert_eq!(ids, ["fay"]);
        assert_eq!(buffer.writes().len(), 1);

        let skipped = adapter
            .state()
            .ignoring_duplicates()
            .with(true, adapter.create_document(&collection, person("ada", "new@example.com")))
            .await
            .unwrap();
        assert_eq!(skipped.sequence().map(crate::value::to_text), stored.sequence().map(crate::value::to_text));
    }

    #[utopia_async::test]
    async fn a_rename_to_another_case_is_read_under_both_spellings() {
        let (_live, dry, buffer) = databases().await;
        let collection = dry.get_collection("people").await.unwrap();
        let adapter = dry.adapter();
        let mut ada = adapter.get_document(&collection, "ada", Vec::new(), false).await.unwrap();
        ada.put("$id", Value::from("ADA")).put("name", Value::from("Countess"));
        adapter.update_document(&collection, "ada", ada, true).await.unwrap();

        for id in ["ada", "ADA"] {
            let read = adapter.get_document(&collection, id, Vec::new(), false).await.unwrap();
            assert_eq!((read.id(), read.get("name")), ("ADA", Some(&Value::from("Countess"))), "read as {id}");
        }
        assert_eq!(names(&dry, vec![]).await, ["Countess", "Bob", "Cy"]);
        assert_eq!(buffer.writes().len(), 1);

        let mut again = adapter.get_document(&collection, "ADA", Vec::new(), false).await.unwrap();
        again.put("$id", Value::from("Ada")).put("name", Value::from("Lovelace"));
        adapter.update_document(&collection, "ADA", again, true).await.unwrap();
        for id in ["ada", "ADA", "Ada"] {
            let read = adapter.get_document(&collection, id, Vec::new(), false).await.unwrap();
            assert_eq!((read.id(), read.get("name")), ("Ada", Some(&Value::from("Lovelace"))), "read as {id}");
        }
        assert_eq!(names(&dry, vec![]).await, ["Lovelace", "Bob", "Cy"]);
    }

    #[utopia_async::test]
    async fn a_buffer_serves_one_tenant_of_shared_tables() {
        let (_live, dry, _buffer) = databases().await;
        let collection = dry.get_collection("people").await.unwrap();
        let adapter = dry.adapter();
        adapter.set_shared_tables(true);
        adapter.set_tenant(Value::Int(1));
        let _ = adapter.get_document(&collection, "ada", Vec::new(), false).await;
        adapter.set_tenant(Value::Int(2));
        let refused = adapter.get_document(&collection, "ada", Vec::new(), false).await.unwrap_err();
        assert!(refused.message().contains("two tenants"), "{refused:?}");
    }

    #[utopia_async::test]
    async fn schema_changes_are_refused() {
        let (_live, dry, _buffer) = databases().await;
        assert!(dry.delete_collection("people").await.is_err());
        assert!(dry.adapter().raw_query().is_none());
    }
}
