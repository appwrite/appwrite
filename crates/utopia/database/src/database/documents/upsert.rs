//! `upsertDocument()`, `upsertDocuments()` and `upsertInBatches()`, with
//! `upsert()`, `upsertBatch()`, `prepareUpsert()`, `findDocumentsToUpsert()`,
//! `checkUpsert()`, `mergeUpsert()`, `lockDocumentsToUpsert()`, `returnWritten()` and `upsertKey()`.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::super::filters::key_text;
use super::super::transactions::AfterCommit;
use super::super::{Callback, Database, internal_attributes};
use super::create::php_empty;
use super::joins::batch_size;
use super::numeric::document_security;
use super::read::empty;
use super::update::{decode_failed, is_as_read, keep_stored, undecoded};
use crate::adapter::Adapter;
use crate::attribute::Attribute;
use crate::cache::Target;
use crate::change::Change;
use crate::collection::Collection;
use crate::document::{self, Document};
use crate::error::{Error, Kind, Mark, Result};
use crate::event::{Domain, Event, Written};
use crate::operator::Operator;
use crate::permission::PermissionType;
use crate::query::Query;
use crate::relationship::{RelationshipSide, RelationshipType};
use crate::validator::structure::Structure;
use crate::value::{Ext, Str, Value, to_text};

/// How many times a batch whose create collided with a concurrent write runs
/// again (`CREATE_RETRIES`).
const CREATE_RETRIES: usize = 2;

/// How many times a locking read that no transaction encloses runs again
/// after a deadlock (`DEADLOCK_RETRIES`).
const DEADLOCK_RETRIES: u64 = 2;

/// The most documents one locking read asks for (`LOCK_BATCH_SIZE`). For more, MariaDB scans and
/// locks the whole table even when told which index to read.
const LOCK_BATCH_SIZE: usize = 500;

/// Handed, as each batch of [`Database::upsert_in_batches`] is written, how
/// many of the documents given the batches written so far hold, and the
/// batch's [`Working`] documents.
pub(crate) type OnBatch<'a> = &'a mut (dyn FnMut(usize, &Working) + Send);

/// A batch's documents as written, or the stored ones it left unchanged, by
/// position among the documents given. Whoever keeps a clone reads them as
/// the batch goes on to read them back, as PHP's batch hands out the very
/// objects it then reads back into.
#[derive(Clone)]
pub(crate) struct Working(Arc<Mutex<Vec<(usize, Document)>>>);

impl Working {
    fn new(documents: Vec<(usize, Document)>) -> Working {
        Working(Arc::new(Mutex::new(documents)))
    }

    /// The documents as they stand, by position among the documents given.
    pub(crate) fn documents(&self) -> Vec<(usize, Document)> {
        self.lock().clone()
    }

    fn lock(&self) -> MutexGuard<'_, Vec<(usize, Document)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sets each changed document to the document the batch holds for it.
    fn hold(&self, changes: &[(usize, Change)], batch: &[Document]) {
        if batch.len() != changes.len() {
            return;
        }
        let mut working = self.lock();
        for ((position, _), document) in changes.iter().zip(batch) {
            if let Ok(at) = working.binary_search_by_key(position, |(held, _)| *held) {
                working[at].1 = document.clone();
            }
        }
    }
}

/// Handed each stored document an upserted document leaves unchanged.
type OnSkip<'a> = &'a mut (dyn FnMut(&Document) + Send);

/// The documents an upsert was given, as PHP leaves the objects it was
/// given: each under the id it was given, or the one assigned it at once;
/// once its batch's transaction commits, or the enclosing one does, as
/// written, or the stored document when it changed nothing. A commit that
/// cannot be confirmed, or one of a transaction begun on the adapter, leaves
/// them as given. An attribute given an operator still holds an operator, not
/// the value it resolved to.
#[derive(Clone, Default)]
pub(crate) struct Given {
    documents: Arc<Mutex<Vec<Document>>>,
    /// The stored id of a single document the upsert left unchanged.
    unchanged: Arc<Mutex<Option<String>>>,
}

impl Given {
    /// The documents as they stand.
    pub(crate) fn documents(&self) -> Vec<Document> {
        self.lock().clone()
    }

    /// The id the single document given is stored under when the upsert left
    /// it unchanged, also when the caller may not read it.
    pub(crate) fn unchanged(&self) -> Option<String> {
        self.unchanged.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Document>> {
        self.documents.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn assign(&self, documents: Vec<Document>) {
        *self.lock() = documents;
    }

    fn hold(&self, written: Vec<(usize, Document)>) {
        let mut documents = self.lock();
        for (position, document) in written {
            if let Some(slot) = documents.get_mut(position) {
                *slot = document;
            }
        }
    }
}

/// What every batch of one upsert shares.
struct Upsert<'a> {
    adapter: Arc<dyn Adapter>,
    collection: &'a Collection,
    attributes: Vec<Attribute>,
    internal: Vec<&'static str>,
    time: String,
    increase: Option<&'a str>,
    kind: Event,
}

/// What a batch's transaction wrote (`upsertBatch()`'s result): its changes
/// by the position of the document given, whether any has an operator, the
/// documents written, the identities it resolved, the stored documents left
/// unchanged, and each document as prepared, or the stored one it left
/// unchanged, by its position.
struct BatchWrite {
    changes: Vec<(usize, Change)>,
    has_operators: bool,
    batch: Vec<Document>,
    identities: Vec<String>,
    skipped: Vec<Document>,
    working: Vec<(usize, Document)>,
}

/// The [`Working`] documents of a batch, and the positions of those it changed, once its own
/// transaction committed, so that a purge listener failing after it does not lose them (`$committed`).
type Committed = Arc<Mutex<Option<(Working, HashSet<usize>)>>>;

/// The duplicate a batch's create collided with, and the [`Database::upsert_key`]
/// of each document the batch created (`Exception\Collision`).
type Collided = (Error, HashSet<String>);

/// Whether a create of which no document is found stored any more collided with one deleted since,
/// so that it can run again (`mayCreateAgain()`): only when the engine named the document id as the
/// colliding key, and no two of the created ids differ only in case, as those collide with each
/// other.
fn may_create_again(duplicate: &Error, created: &HashSet<String>) -> bool {
    let folded: HashSet<String> = created.iter().map(|key| key.to_ascii_lowercase()).collect();
    duplicate.is_marked(Mark::Identifier) && folded.len() == created.len()
}

/// A document an upsert prepared (`prepareUpsert()`'s result).
enum Prepared {
    /// The change to write.
    Changed(Change),
    /// The document as compared, which leaves the stored one unchanged.
    Unchanged(Document),
}

/// A document an upsert merged onto the stored one (`mergeUpsert()`'s result).
enum Merged {
    /// The encoded document to write.
    Changed(Document),
    /// The document as compared, which leaves the stored one unchanged.
    Unchanged(Document),
}

/// Runs a locking read that no transaction encloses, and runs it again after
/// a deadlock or a serialization failure, at most [`DEADLOCK_RETRIES`] times
/// (`repeatOnDeadlock()`). A lock wait timeout is returned at once, as it
/// already waited the engine's limit.
async fn repeat_on_deadlock<T, F, Fut>(mut read: F) -> Result<T>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T>>,
{
    let mut attempt = 0;
    loop {
        match read().await {
            Err(error)
                if attempt < DEADLOCK_RETRIES
                    && error.kind() == Kind::Contention
                    && matches!(error.state(), Some("40001" | "40P01")) =>
            {
                attempt += 1;
                utopia_async::sleep(Duration::from_millis(50 * attempt)).await;
            }
            result => return result,
        }
    }
}

impl Database {
    /// Creates the document, or updates the stored one of its id
    /// (`upsertDocument()`); returns it as written, or the stored one when
    /// nothing changed, which dispatches no event.
    ///
    /// Fails as [`Database::upsert_documents`] does.
    pub async fn upsert_document(&self, collection: &str, document: Document) -> Result<Document> {
        if let Some(parts) = self.mirror_parts() {
            return Box::pin(parts.upsert_document(self, collection, document)).await;
        }
        self.upsert_document_tracked(collection, document, None).await
    }

    /// [`Database::upsert_document`], leaving in `given` the document as PHP
    /// leaves the object it was given ([`Given`]).
    pub(crate) async fn upsert_document_tracked(
        &self,
        collection: &str,
        document: Document,
        given: Option<&Given>,
    ) -> Result<Document> {
        let mut id = document.id().to_owned();
        let mut result: Option<(Document, bool)> = None;
        {
            let mut record = |(upserted, previous): (Document, Option<Document>)| -> Result<()> {
                result = Some((upserted, previous.is_none()));
                Ok(())
            };
            let mut skip = |stored: &Document| id = stored.id().to_owned();
            self.upsert(
                collection,
                vec![document],
                1,
                Some(&mut record),
                None,
                given,
                Some(&mut skip),
                None,
                Event::DocumentUpsert,
            )
            .await?;
        }

        let Some((result, created)) = result else {
            if let Some(given) = given {
                *given.unchanged.lock().unwrap_or_else(PoisonError::into_inner) = Some(id.clone());
            }
            return self.skip_query_hooks(self.get_document(collection, &id, Vec::new(), false)).await;
        };

        let listeners = self.listens(Event::DocumentUpsert);
        if !listeners.is_empty() {
            let event =
                Domain::DocumentUpserted { collection: collection.to_owned(), document: result.clone(), created };
            self.dispatch(&event, &listeners).await?;
        }

        Ok(result)
    }

    /// Upserts documents in batches of at most `batch_size`
    /// (`upsertDocuments()`); with `increase`, an update adds the new
    /// value of that attribute to the stored one. Each batch is written in a
    /// transaction of its own: with none open each commits on its own, so a
    /// failing batch leaves the earlier ones written; inside an enclosing
    /// transaction they belong to it. `on_next` is handed each written
    /// document once its batch is written, and the stored one it replaced
    /// (`None` when it was created); an error it returns aborts the call.
    /// Returns how many were written.
    ///
    /// Fails ([`crate::Kind::Database`]) for an adapter without upserts or a
    /// missing tenant, ([`crate::Kind::Limit`]) for a batch above
    /// [`super::super::BATCH_SIZE`], ([`crate::Kind::Authorization`]) without
    /// create (or update) permission, ([`crate::Kind::Structure`]) for an
    /// invalid document, ([`crate::Kind::Duplicate`]) when two documents
    /// resolve to the same stored document, in any batch.
    pub async fn upsert_documents(
        &self,
        collection: &str,
        documents: Vec<Document>,
        batch_size: i64,
        on_next: Option<&mut dyn Callback<(Document, Option<Document>)>>,
        increase: Option<&str>,
    ) -> Result<i64> {
        if let Some(parts) = self.mirror_parts() {
            return Box::pin(parts.upsert_documents(self, collection, documents, batch_size, on_next, increase)).await;
        }
        self.upsert_in_batches(collection, documents, batch_size, on_next, increase, None).await
    }

    /// [`Database::upsert_documents`], handing `on_batch`, as each batch is
    /// written, how many of the documents given the batches written so far
    /// hold, in the order given, and what the batch wrote of each of its
    /// documents, or the stored one it left unchanged, by its position among
    /// those given: what the documents given hold once the write commits
    /// (`upsertInBatches()`). The [`Working`] documents it is handed go on to
    /// hold them as the write reads them back.
    pub(crate) async fn upsert_in_batches(
        &self,
        collection: &str,
        documents: Vec<Document>,
        batch_size: i64,
        on_next: Option<&mut dyn Callback<(Document, Option<Document>)>>,
        increase: Option<&str>,
        on_batch: Option<OnBatch<'_>>,
    ) -> Result<i64> {
        let given = !documents.is_empty();
        let (created, updated, created_ids, updated_ids, written) = self
            .upsert(
                collection,
                documents,
                self::batch_size(batch_size)?,
                on_next,
                increase,
                None,
                None,
                on_batch,
                Event::DocumentsUpsert,
            )
            .await?;

        let listeners = if given { self.listens(Event::DocumentsUpsert) } else { Vec::new() };
        if !listeners.is_empty() {
            let event =
                Domain::document_batch_upserted_ids(collection, created, updated, created_ids, updated_ids, written);
            self.dispatch(&event, &listeners).await?;
        }

        Ok(created + updated)
    }

    /// The upsert both entry points share (`upsert()`): how many documents
    /// were created and how many updated, their ids, and what was written.
    #[expect(
        clippy::too_many_arguments,
        reason = "independent inputs; bundling them into a struct is an API change, outside the lint policy"
    )]
    async fn upsert(
        &self,
        collection: &str,
        documents: Vec<Document>,
        batch_size: i64,
        on_next: Option<&mut dyn Callback<(Document, Option<Document>)>>,
        increase: Option<&str>,
        given: Option<&Given>,
        mut on_skip: Option<OnSkip<'_>>,
        mut on_batch: Option<OnBatch<'_>>,
        kind: Event,
    ) -> Result<(i64, i64, Vec<String>, Vec<String>, Vec<Written>)> {
        let mut on_next = on_next;
        let adapter = self.inner.adapter.clone();
        if adapter.upserts().is_none() {
            return Err(Error::database("Adapter does not support upserts"));
        }

        if adapter.shared_tables() && !adapter.tenant_per_document() && php_empty(&adapter.tenant()) {
            return Err(Error::database("Missing tenant. Tenant must be set when table sharing is enabled."));
        }
        if !adapter.shared_tables() && adapter.tenant_per_document() {
            return Err(Error::database("Shared tables must be enabled if tenant per document is enabled."));
        }

        if documents.is_empty() {
            return Ok((0, 0, Vec::new(), Vec::new(), Vec::new()));
        }

        let collection = self.silent(self.get_collection(collection)).await?;
        let time = crate::datetime::now();
        let mut created = 0;
        let mut updated = 0;
        let mut created_ids: Vec<String> = Vec::new();
        let mut updated_ids: Vec<String> = Vec::new();
        let mut written: Vec<Written> = Vec::new();

        let mut documents = documents;
        for document in &mut documents {
            if document.id().is_empty() {
                document.put(document::ID, Value::Str(Str::from(crate::id::unique()?)));
            }
        }
        if let Some(given) = given {
            given.assign(documents.clone());
        }

        for document in &documents {
            self.check_nesting(&collection, document).await?;
        }

        let has_relationships = !Database::relationship_attributes(&collection)?.is_empty();
        let preparation = if has_relationships { self.nested_preparation(None, false) } else { None };
        let mut input: Vec<(usize, Document)> = Vec::with_capacity(documents.len());
        for (position, document) in documents.into_iter().enumerate() {
            let id = document.id().to_owned();
            let document = Box::pin(self.decode_read_as_stored(&collection, document, &id)).await?;
            input.push((position, self.prepare_nested_copy(&collection, document, preparation.as_ref()).await?));
        }

        let identities: Vec<String> = input.iter().map(|(_, document)| self.document_identity(document)).collect();
        // Required because *some* databases allow duplicate ids for upserts.
        if has_duplicates(&identities) {
            return Err(Error::duplicate("Duplicate document IDs found in the input array."));
        }

        let upsert = Upsert {
            adapter: adapter.clone(),
            collection: &collection,
            attributes: collection.attributes()?.to_vec(),
            internal: internal_attributes(true).iter().map(|attribute| attribute.key.as_str()).collect(),
            time,
            increase,
            kind,
        };
        if input.len() > batch_size as usize {
            self.check_upsert(&upsert, &input, batch_size as usize).await?;
        }

        let mut resolved: HashSet<String> = HashSet::new();
        let mut count = 0;
        for input in input.chunks(batch_size as usize) {
            count += input.len();
            let committed: Option<Committed> = (given.is_some() || on_batch.is_some()).then(Committed::default);
            // Boxed: the batch relates its nested documents inside its transaction, and inline,
            // unoptimized builds copy its future into every layer around it
            let result = Box::pin(self.upsert_batch(&upsert, input, &resolved, committed.as_ref())).await;
            let BatchWrite { changes, has_operators, batch, identities, skipped, working } = match result {
                Ok(written) => written,
                Err(error) => {
                    let committed =
                        committed.and_then(|held| held.lock().unwrap_or_else(PoisonError::into_inner).take());
                    if let Some((working, changed)) = committed {
                        let mut documents = working.documents();
                        for (_, document) in documents.iter_mut().filter(|(position, _)| changed.contains(position)) {
                            let cast = self.cast_after_document(&collection, document.clone())?;
                            *document = self.decode(&collection, cast, &[]).await?;
                        }
                        let working = Working::new(documents);
                        if let Some(on_batch) = on_batch.as_deref_mut() {
                            on_batch(count, &working);
                        }
                        self.return_written(given, working.documents());
                    }
                    return Err(error);
                }
            };
            resolved.extend(identities);
            let working = Working::new(working);
            working.hold(&changes, &batch);

            if let Some(on_batch) = on_batch.as_deref_mut() {
                on_batch(count, &working);
            }

            if let Some(on_skip) = on_skip.as_deref_mut() {
                for stored in &skipped {
                    on_skip(stored);
                }
            }

            if changes.is_empty() {
                self.return_written(given, working.documents());
                continue;
            }

            let mut batch = batch;
            for (document, (_, change)) in batch.iter_mut().zip(&changes) {
                let sequence = |held: &Document| held.sequence().is_some_and(|sequence| !php_empty(sequence));
                if !sequence(document) && sequence(&change.old) {
                    let stored = change.old.sequence().cloned().unwrap_or(Value::Null);
                    document.put(document::SEQUENCE, stored);
                }
            }

            // The row is stored, so a failed read for the readback alone must not fail the write.
            // It leaves the upsert without a readback.
            if on_next.is_some() || has_relationships {
                batch = adapter.get_sequences(&collection, batch).await?;
                super::super::readback::observe(self, &collection, &batch);
            } else if super::super::readback::capturing()
                && let Ok(filled) = adapter.get_sequences(&collection, batch.clone()).await
            {
                super::super::readback::observe(self, &collection, &filled);
                batch = filled;
            }

            for (document, (_, change)) in batch.iter().zip(&changes) {
                written.push(Written::of(document, change.old.is_empty()));
                if change.old.is_empty() {
                    created += 1;
                    created_ids.push(document.id().to_owned());
                } else {
                    updated += 1;
                    updated_ids.push(document.id().to_owned());
                }
            }

            if let Some(hook) = self.relationship_hook()
                && !hook.is_in_batch_population()
                && hook.is_enabled()
            {
                let depth = hook.fetch_depth();
                batch = self
                    .silent(self.skip_query_hooks(hook.populate_documents(batch, &collection, depth, Vec::new())))
                    .await?;
            }

            let refetched = has_operators && on_next.is_some();
            if refetched {
                working.hold(&changes, &batch);
                batch = self.refetch_documents(&collection, batch, Vec::new()).await?;
            }

            let mut batch = self.cast_after(&collection, batch)?;
            if !has_operators {
                let mut decoded = Vec::with_capacity(batch.len());
                for document in batch {
                    decoded.push(self.decode(&collection, document, &[]).await?);
                }
                batch = decoded;
            }
            if !refetched {
                working.hold(&changes, &batch);
            }

            let batch = self.decorate_documents(Event::DocumentsUpsert, &collection, batch).await?;
            self.return_written(given, working.documents());

            for (document, (_, change)) in batch.into_iter().zip(&changes) {
                let mut old = change.old.clone();
                if !old.is_empty() {
                    old = self.cast_after_document(&collection, old)?;
                }
                if let Some(callback) = on_next.as_deref_mut() {
                    callback.call((document, if old.is_empty() { None } else { Some(old) })).await?;
                }
            }
        }

        Ok((created, updated, created_ids, updated_ids, written))
    }

    /// Checks every document of an upsert of several batches against the
    /// stored documents, without locks, before the first batch is written
    /// (`checkUpsert()`): each batch commits on its own, so a document
    /// refused in a later one would leave the earlier ones written. Each
    /// batch checks its documents again as locked, so only a concurrent
    /// write can still fail a later batch.
    async fn check_upsert(&self, upsert: &Upsert<'_>, input: &[(usize, Document)], batch_size: usize) -> Result<()> {
        let mut identities: Vec<String> = Vec::with_capacity(input.len());
        for batch in input.chunks(batch_size) {
            let find = Box::pin(self.find_documents_to_upsert(upsert.collection, batch, false));
            let stored: HashMap<String, Document> = self.with_decoded_reads(find).await?.into_iter().collect();
            for (_, document) in batch {
                let old = stored.get(&self.upsert_key(document)).cloned().unwrap_or_default();
                identities.push(self.document_identity(if old.is_empty() { document } else { &old }));
                self.merge_upsert(upsert, document.clone(), &old, &old).await?;
            }
        }
        if has_duplicates(&identities) {
            return Err(Error::duplicate("Duplicate document IDs found in the input array."));
        }
        Ok(())
    }

    /// Writes one batch of an upsert in a transaction of its own, merging
    /// each document onto its stored document as locked there
    /// (`upsertBatch()`). A document with no stored document is created, and
    /// a concurrent write that created it first fails the batch: when the
    /// failed write ran in a transaction, which rolls the whole batch back,
    /// the batch runs again, at most [`CREATE_RETRIES`] times. It then finds
    /// the document stored, or, when it was deleted meanwhile and no
    /// transaction encloses the upsert, creates it. Without a transaction the
    /// writes before it stay applied, so running them again could apply an
    /// increase twice: the failure is returned instead.
    ///
    /// Fails ([`crate::Kind::Duplicate`]) when the create collided with
    /// nothing a locked read finds stored and may not run again
    /// ([`may_create_again`]), or on its last attempt.
    async fn upsert_batch(
        &self,
        upsert: &Upsert<'_>,
        input: &[(usize, Document)],
        resolved: &HashSet<String>,
        committed: Option<&Committed>,
    ) -> Result<BatchWrite> {
        let mut failure: Option<Collided> = None;
        let mut attempt = 0;
        loop {
            // Populated from the locked rows instead
            let lock = failure.is_some();
            let find = || self.skip_relationships(self.find_documents_to_upsert(upsert.collection, input, lock));
            let stored = if lock && !upsert.adapter.in_transaction() {
                Box::pin(repeat_on_deadlock(find)).await?
            } else {
                find().await?
            };
            if let Some((duplicate, created)) = failure.take()
                && !stored.iter().any(|(key, _)| created.contains(key))
                && (upsert.adapter.in_transaction() || !may_create_again(&duplicate, &created))
            {
                return Err(duplicate);
            }

            let collision: Mutex<Option<Collided>> = Mutex::new(None);
            let write = || self.write_upsert_batch(upsert, input, &stored, resolved, &collision, committed);
            match self.with_invalidation_scope(self.with_adapter_transaction(write)).await {
                Ok(written) => return Ok(written),
                Err(error) if error.kind() == Kind::Collision => {
                    let Some(collided) = collision.into_inner().unwrap_or_else(PoisonError::into_inner) else {
                        return Err(error);
                    };
                    if attempt >= CREATE_RETRIES {
                        return Err(collided.0);
                    }
                    failure = Some(collided);
                    attempt += 1;
                }
                Err(error) => return Err(error),
            }
        }
    }

    /// The write of [`Database::upsert_batch`] inside its transaction: locks
    /// the stored documents found, prepares each document onto its own,
    /// and writes the changes. A create the adapter refuses as a duplicate
    /// inside a transaction fails ([`crate::Kind::Collision`]), holding the
    /// duplicate and the documents created in `collision`.
    async fn write_upsert_batch(
        &self,
        upsert: &Upsert<'_>,
        input: &[(usize, Document)],
        stored: &[(String, Document)],
        resolved: &HashSet<String>,
        collision: &Mutex<Option<Collided>>,
        committed: Option<&Committed>,
    ) -> Result<BatchWrite> {
        let collection = upsert.collection;
        let existing = Box::pin(self.lock_documents_to_upsert(collection, stored)).await?;
        let mut changes: Vec<(usize, Change)> = Vec::new();
        let mut working: Vec<(usize, Document)> = Vec::with_capacity(input.len());
        let mut identities: Vec<String> = Vec::new();
        let mut skipped: Vec<Document> = Vec::new();
        let mut creating: HashSet<String> = HashSet::new();
        let mut has_operators = false;

        for (position, document) in input {
            let key = self.upsert_key(document);
            let (old, row) = existing.get(&key).cloned().unwrap_or_default();
            if !old.is_empty() {
                identities.push(self.document_identity(&old));
            }

            match Box::pin(self.prepare_upsert(upsert, document.clone(), &old, &row)).await? {
                Prepared::Unchanged(compared) => {
                    if old.is_empty() {
                        working.push((*position, compared));
                    } else {
                        skipped.push(old.clone());
                        working.push((*position, old));
                    }
                }
                Prepared::Changed(change) => {
                    if old.is_empty() {
                        identities.push(self.document_identity(&change.new));
                        creating.insert(key);
                    }
                    has_operators = has_operators
                        || !Operator::extract_operators(change.new.as_array().clone()).operators.is_empty();
                    working.push((*position, change.new.clone()));
                    changes.push((*position, change));
                }
            }
        }

        if has_duplicates(&identities) || identities.iter().any(|identity| resolved.contains(identity)) {
            return Err(Error::duplicate("Duplicate document IDs found in the input array."));
        }

        if changes.is_empty() {
            return Ok(BatchWrite { changes, has_operators: false, batch: Vec::new(), identities, skipped, working });
        }

        let targets: Vec<Target> = changes.iter().map(|(_, change)| Target::Document(change.new.clone())).collect();
        self.block_mutation(Event::DocumentsUpsert, &targets).await?;

        let Some(upserts) = upsert.adapter.upserts() else {
            return Err(Error::database("Adapter does not support upserts"));
        };
        let created: Vec<bool> = changes.iter().map(|(_, change)| change.old.is_empty()).collect();
        let writing: Vec<Change> = changes.iter().map(|(_, change)| change.clone()).collect();
        let batch =
            match self.authorization().skip(upserts.upsert_documents(collection, writing, upsert.increase)).await {
                Ok(batch) => batch,
                Err(error)
                    if error.is_a(Kind::Duplicate) && !creating.is_empty() && upsert.adapter.in_transaction() =>
                {
                    let collided = Error::collision(error.clone());
                    *collision.lock().unwrap_or_else(PoisonError::into_inner) = Some((error, creating));
                    return Err(collided);
                }
                Err(error) => return Err(error),
            };

        if let [one] = batch.as_slice() {
            self.observe_written(collection.id(), one);
        }
        if !batch.is_empty() {
            self.join(upsert.kind, || upserted(collection.id(), &batch, &created, upsert.kind)).await?;
        }

        for document in &batch {
            self.with_document_tenant(document, self.advance_collection_cache_epoch(collection.id(), document.id()))
                .await?;
        }

        self.queue_document_purges(collection.id(), &batch).await?;

        if let (Some(committed), Some(context)) = (committed, self.context()) {
            let (committed, written) = (committed.clone(), Working::new(working.clone()));
            written.hold(&changes, &batch);
            let changed = changes.iter().map(|(position, _)| *position).collect();
            let keep = move || *committed.lock().unwrap_or_else(PoisonError::into_inner) = Some((written, changed));
            context.state().after_commit.push(AfterCommit::Confirmed(Box::new(keep)));
        }

        Ok(BatchWrite { changes, has_operators, batch, identities, skipped, working })
    }

    /// Merges a document an upsert was given ([`Database::merge_upsert`]),
    /// relates it, and prepares it for the adapter (`prepareUpsert()`).
    async fn prepare_upsert(
        &self,
        upsert: &Upsert<'_>,
        document: Document,
        old: &Document,
        row: &Document,
    ) -> Result<Prepared> {
        let collection = upsert.collection;
        let mut document = match self.merge_upsert(upsert, document, old, row).await? {
            Merged::Changed(document) => document,
            Merged::Unchanged(document) => return Ok(Prepared::Unchanged(document)),
        };

        if let Some(hook) = self.relationship_hook().filter(|hook| hook.is_enabled()) {
            document = self.silent(hook.after_document_create(collection, document)).await?;
        }

        Ok(Prepared::Changed(Change::new(
            self.cast_before(collection, old.clone())?,
            self.cast_before(collection, document)?,
        )))
    }

    /// Merges a document an upsert was given onto the stored document it
    /// updates (`old`, empty when it is created), whose locked row is `row`,
    /// and checks that the caller may write it and that it is valid
    /// (`mergeUpsert()`). Writes nothing.
    ///
    /// Fails ([`crate::Kind::Authorization`]) without create (or update)
    /// permission, ([`crate::Kind::Database`]) for a tenant missing or
    /// changed, ([`crate::Kind::Structure`]) for an invalid document, and
    /// ([`crate::Kind::Conflict`]) for a stored document changed after the
    /// request.
    async fn merge_upsert(
        &self,
        upsert: &Upsert<'_>,
        document: Document,
        old: &Document,
        row: &Document,
    ) -> Result<Merged> {
        let collection = upsert.collection;
        let adapter = &upsert.adapter;
        let mut document = document;
        if !old.is_empty() && old.id() != document.id() {
            document.put(document::ID, Value::Str(Str::from(old.id())));
        }

        let mut document = self.remove_unknown_attributes(collection, document, None);
        let unchanged = self.round_operators(collection, &mut document)?;
        if !old.is_empty() {
            keep_stored(&mut document, old, &unchanged);
        }

        name_unnamed_operators_after_their_keys(&mut document);
        let extracted = Operator::extract_operators(document.as_array().clone());
        let updates: Vec<(String, Value)> = extracted
            .updates
            .iter()
            .map(|(key, value)| (key_text(&key), value.clone()))
            .filter(|(key, _)| !upsert.internal.contains(&key.as_str()))
            .collect();

        let mut keep_permissions = true;
        if document.has(document::PERMISSIONS) {
            let mut stored = old.permissions()?;
            let mut given = document.permissions()?;
            stored.sort();
            given.sort();
            keep_permissions = stored == given;
        }

        let changed = old.is_empty()
            || !extracted.operators.is_empty()
            || upsert.increase.is_some_and(|increase| !increase.is_empty())
            || !keep_permissions
            || changes_stored(old, &updates, upsert)?;

        // Checked before the unchanged skip below: otherwise a caller without permission could
        // tell an unchanged copy of a document it cannot read (skipped) from any other payload
        // (refused), learning its contents.
        if old.is_empty() {
            self.authorize_permissions(
                PermissionType::Create,
                collection.permissions_by_type(PermissionType::Create)?,
            )?;
        } else {
            let mut permissions = collection.permissions_by_type(PermissionType::Update)?;
            if document_security(collection) {
                permissions.extend(old.permissions_by_type(PermissionType::Update)?);
            }
            self.authorize_permissions(PermissionType::Update, permissions)?;
        }

        if !changed {
            return Ok(Merged::Unchanged(document));
        }

        let preserve_dates = self.is_preserving_dates();
        let updated_at = document.updated_at().map(str::to_owned);
        let now = if old.is_empty() {
            upsert.time.clone()
        } else {
            crate::datetime::now_after(old.updated_at().filter(|updated_at| !updated_at.is_empty()))?
        };
        let id = if empty(document.id()) { crate::id::unique()? } else { document.id().to_owned() };
        document
            .put(document::ID, Value::Str(Str::from(id)))
            .put(document::COLLECTION, Value::Str(Str::from(collection.id())))
            .put(
                document::UPDATED_AT,
                Value::Str(Str::from(match updated_at {
                    Some(updated_at) if preserve_dates => updated_at,
                    _ => now,
                })),
            );

        if !self.is_preserving_sequence() {
            document.remove(document::SEQUENCE);
        }

        let created_at = match document.created_at().map(str::to_owned) {
            Some(created_at) if preserve_dates => Value::Str(Str::from(created_at)),
            _ if old.is_empty() => Value::Str(Str::from(upsert.time.as_str())),
            _ => old.created_at().map_or(Value::Null, |created_at| Value::Str(Str::from(created_at))),
        };
        document.put(document::CREATED_AT, created_at);

        for declared in &upsert.attributes {
            if document.has(&declared.key) || (declared.required && old.is_empty()) {
                continue;
            }
            if declared.relationship.is_some() && !old.is_empty() {
                keep_stored_relationship(&mut document, row, declared);
                continue;
            }
            let value = old.get_or(&declared.key, &declared.default).clone();
            document.put(declared.key.as_str(), value);
        }

        if keep_permissions {
            let permissions = old.permissions()?.into_iter().map(|permission| Value::Str(Str::from(permission)));
            document.put(document::PERMISSIONS, crate::value::list(permissions));
        }

        if adapter.shared_tables() {
            if adapter.tenant_per_document() {
                let Some(tenant) = document.tenant() else {
                    return Err(Error::database(
                        "Missing tenant. Tenant must be set when tenant per document is enabled.",
                    ));
                };
                if !old.is_empty() && !old.tenant().is_some_and(|stored| stored.strict_eq(&tenant)) {
                    return Err(Error::database("Tenant cannot be changed."));
                }
            } else {
                document.put(document::TENANT, adapter.tenant());
            }
        }

        let undecoded = undecoded(collection, old, &document)?;
        let mut document = self.encode_decoded(collection, document, true, &[]).await?;
        self.keep_undecoded(collection, old, &mut document, &undecoded).await?;

        if self.is_validating() {
            let validator = Structure::new(collection.document().clone(), self.profile())
                .current_document(if old.is_empty() { None } else { Some(old.clone()) });
            if !validator.validate(&mut document)? {
                return Err(Error::structure(validator.description()));
            }
        }

        if !old.is_empty() {
            self.assert_not_updated_after_request(old.updated_at(), true)?;
        }

        Ok(Merged::Changed(document))
    }

    /// Leaves each document given holding what was written of it
    /// (`returnWritten()`): at once when the batch's transaction was the
    /// outermost, else once the outermost transaction commits, so that a
    /// retried transaction writes the documents as given again. A commit
    /// that cannot be confirmed, or a transaction begun on the adapter,
    /// leaves them as given.
    fn return_written(&self, given: Option<&Given>, working: Vec<(usize, Document)>) {
        let Some(given) = given.cloned() else { return };
        if let Some(context) = self.context() {
            context.state().after_commit.push(AfterCommit::Confirmed(Box::new(move || given.hold(working))));
            return;
        }
        if !self.inner.adapter.in_transaction() {
            given.hold(working);
        }
    }

    /// The stored documents an upsert batch updates, by the
    /// [`Database::upsert_key`] of the document requesting each, in a bounded
    /// number of reads per tenant instead of one per document
    /// (`findDocumentsToUpsert()`). Read before the batch's transaction
    /// begins, so that on MySQL and MariaDB the transaction's first read is
    /// the one locking the rows found. Without `lock` nothing is locked: a
    /// locking read of an id that is not stored locks the gap it would be
    /// inserted into, and two batches creating into the same gaps deadlock.
    /// With `lock` the reads see the latest committed rows, also under the
    /// snapshot of an enclosing transaction.
    async fn find_documents_to_upsert(
        &self,
        collection: &Collection,
        documents: &[(usize, Document)],
        lock: bool,
    ) -> Result<Vec<(String, Document)>> {
        let per_tenant = self.shared_tables() && self.tenant_per_document();

        let mut batches: Vec<(String, Value, Vec<String>)> = Vec::new();
        for (_, document) in documents {
            let tenant = if per_tenant { document.tenant().unwrap_or(Value::Null) } else { Value::Null };
            push_id(&mut batches, tenant, document.id());
        }

        let size = if lock { self.lock_size() } else { self.max_query_values().max(1) as usize };
        let mut existing: Vec<(String, Document)> = Vec::new();
        for (key, tenant, ids) in &batches {
            let ids = unique(ids);

            let mut stored: HashMap<String, Document> = HashMap::new();
            for chunk in ids.chunks(size) {
                for document in self.read_to_upsert(collection, document::ID, chunk.to_vec(), tenant, lock).await? {
                    stored.insert(self.upsert_key(&document), document);
                }
            }

            if stored.is_empty() {
                continue;
            }

            let mut missed: Vec<(String, String)> = Vec::new();
            for id in &ids {
                let requested = if per_tenant { format!("{key}:{id}") } else { id.clone() };
                match stored.get(&requested) {
                    Some(document) => existing.push((requested, document.clone())),
                    None => missed.push((requested, id.clone())),
                }
            }

            // The engine compares ids in its own collation, which can ignore case and accents: a
            // request for `ABC` then finds the stored `abc`, keyed under the stored spelling. The
            // request would miss it, be authorized as a create, and overwrite `abc` through the
            // unique `_uid` conflict. Whether `abc` was also requested exactly does not matter, so
            // read the missed ids again on their own: any row that comes back is a variant of one of
            // them, and only then is each missed id looked up alone. A variant is among the rows the
            // batch already read, so a batch that read none has no variant.
            for chunk in missed.chunks(size) {
                let chunk_ids: Vec<String> = chunk.iter().map(|(_, id)| id.clone()).collect();
                if self.read_to_upsert(collection, document::ID, chunk_ids, tenant, lock).await?.is_empty() {
                    continue;
                }
                for (requested, id) in chunk {
                    let found = self.read_to_upsert(collection, document::ID, vec![id.clone()], tenant, lock).await?;
                    if let Some(variant) = found.into_iter().next() {
                        existing.push((requested.clone(), variant));
                    }
                }
            }
        }

        Ok(existing)
    }

    /// Locks the stored documents an upsert batch found until the
    /// transaction it runs in ends, and reads them as locked, to merge onto
    /// (`lockDocumentsToUpsert()`): each with its relationships populated,
    /// and as stored, by the same keys. The rows are locked by their
    /// sequences, in ascending order, so that two batches of the same
    /// documents wait for each other instead of deadlocking, and a
    /// concurrent change of an id's spelling is kept. A row gone since,
    /// replaced under its id, or renamed to another id is not matched, so
    /// its document is created.
    async fn lock_documents_to_upsert(
        &self,
        collection: &Collection,
        stored: &[(String, Document)],
    ) -> Result<HashMap<String, (Document, Document)>> {
        let per_tenant = self.shared_tables() && self.tenant_per_document();
        let tenant_of =
            |document: &Document| if per_tenant { document.tenant().unwrap_or(Value::Null) } else { Value::Null };
        let sequence_of = |document: &Document| document.sequence().map(to_text).unwrap_or_default();
        let locked_key = |document: &Document| {
            let tenant = tenant_of(document);
            let tenant = if matches!(tenant, Value::Null) { String::new() } else { to_text(&tenant) };
            format!("{tenant}\0{}", sequence_of(document))
        };

        let mut batches: Vec<(String, Value, Vec<String>)> = Vec::new();
        for (_, document) in stored {
            push_id(&mut batches, tenant_of(document), &sequence_of(document));
        }

        let size = self.lock_size();
        let mut rows: HashMap<String, (Document, Document)> = HashMap::with_capacity(stored.len());
        for (_, tenant, sequences) in &batches {
            let mut sequences = unique(sequences);
            // Numbers of different lengths in number order; an id that is no number keeps text order.
            sequences.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));

            let mut locked: Vec<Document> = Vec::with_capacity(sequences.len());
            for chunk in sequences.chunks(size) {
                let read = self.read_to_upsert(collection, document::SEQUENCE, chunk.to_vec(), tenant, true);
                locked.extend(self.skip_relationships(read).await?);
            }
            let populated = self.populate_to_upsert(collection, &locked, tenant).await?;
            for (populated, row) in populated.into_iter().zip(locked) {
                rows.insert(locked_key(&row), (populated, row));
            }
        }

        let mut existing = HashMap::with_capacity(stored.len());
        for (requested, document) in stored {
            let Some((populated, row)) = rows.get(&locked_key(document)) else { continue };
            if row.id() != document.id() {
                // Only the engine can tell another spelling of the id from another id
                let ids = vec![document.id().to_owned()];
                let tenant = tenant_of(document);
                let read = self.read_to_upsert(collection, document::ID, ids, &tenant, true);
                let named = self.skip_relationships(read).await?;
                if !named.iter().any(|named| locked_key(named) == locked_key(row)) {
                    continue;
                }
            }
            existing.insert(requested.clone(), (populated.clone(), row.clone()));
        }
        Ok(existing)
    }

    /// Copies of one tenant's locked rows with their relationships
    /// populated, in the same order (`populateToUpsert()`): with every
    /// related document, also one the caller cannot read, and of the tenant
    /// that holds the rows.
    async fn populate_to_upsert(
        &self,
        collection: &Collection,
        rows: &[Document],
        tenant: &Value,
    ) -> Result<Vec<Document>> {
        let copies = rows.to_vec();
        let Some(hook) = self.relationship_hook() else { return Ok(copies) };
        if copies.is_empty()
            || hook.is_in_batch_population()
            || !hook.is_enabled()
            || Database::relationship_attributes(collection)?.is_empty()
        {
            return Ok(copies);
        }
        let depth = hook.fetch_depth();
        self.read_stored_for(tenant, hook.populate_documents(copies, collection, depth, Vec::new())).await
    }

    /// How many documents one locking read asks for (`lockSize()`).
    fn lock_size(&self) -> usize {
        LOCK_BATCH_SIZE.min(self.max_query_values().max(1) as usize)
    }

    /// The stored documents whose `attribute` holds one of `values`, read
    /// for an upsert (`readToUpsert()`); with `lock`, locked until the open
    /// transaction ends.
    async fn read_to_upsert(
        &self,
        collection: &Collection,
        attribute: &str,
        values: Vec<String>,
        tenant: &Value,
        lock: bool,
    ) -> Result<Vec<Document>> {
        let queries = vec![Query::equal(attribute, values), Query::limit(self.max_query_values())];
        self.read_stored_for(tenant, self.fetch(collection, queries, PermissionType::Update, false, lock)).await
    }

    /// Runs a read of what an upsert merges onto, whatever the caller may
    /// read, without query hooks or events, as the tenant that holds it
    /// (`readStoredFor()`).
    async fn read_stored_for(
        &self,
        tenant: &Value,
        read: impl Future<Output = Result<Vec<Document>>> + Send,
    ) -> Result<Vec<Document>> {
        let authorization = self.authorization();
        let read = authorization.skip(self.silent(self.skip_query_hooks(read)));
        if self.shared_tables() && self.tenant_per_document() {
            self.with_tenant(tenant.clone(), read).await
        } else {
            read.await
        }
    }

    /// The identity of a document within one upsert batch (`upsertKey()`):
    /// with the tenant when a batch can span tenants.
    fn upsert_key(&self, document: &Document) -> String {
        if self.shared_tables() && self.tenant_per_document() {
            let tenant = document.tenant().map(|tenant| to_text(&tenant)).unwrap_or_default();
            format!("{tenant}:{}", document.id())
        } else {
            document.id().to_owned()
        }
    }
}

/// Keeps the links of a relationship an upsert leaves out as they are
/// stored (`keepStoredRelationship()`). The related documents of the stored
/// document were read without a lock, possibly from an older snapshot that
/// cannot see them, so relating them again could restore links a concurrent
/// write replaced, or clear one it cannot read: a side that stores the
/// related id keeps the id its locked `row` stores, and a side that stores
/// nothing is left out, so nothing is related.
fn keep_stored_relationship(document: &mut Document, row: &Document, attribute: &Attribute) {
    let Some(relationship) = &attribute.relationship else { return };
    let parent = attribute.side == Some(RelationshipSide::Parent);
    let stores_key = match relationship.kind {
        RelationshipType::OneToOne => parent || relationship.two_way,
        RelationshipType::OneToMany => !parent,
        RelationshipType::ManyToOne => parent,
        RelationshipType::ManyToMany => false,
    };
    if !stores_key {
        return;
    }
    document.put(attribute.key.as_str(), row.get(&attribute.key).cloned().unwrap_or(Value::Null));
}

/// Whether an upsert's `updates` differ from the stored document's
/// attributes (`changesStored()`). Omitted declared attributes keep their
/// stored values, so only omitted undeclared ones are removals. What was read
/// of a value that does not decode only equals itself: an empty value given
/// for it replaces it.
fn changes_stored(old: &Document, updates: &[(String, Value)], upsert: &Upsert<'_>) -> Result<bool> {
    let stored = old.attributes();
    for (key, value) in updates {
        let previous = stored.get_str(key).cloned().unwrap_or(Value::Null);
        let declared = upsert.attributes.iter().find(|declared| declared.key == *key);
        let same = if declared.is_some_and(|attribute| decode_failed(attribute, &previous)) {
            is_as_read(key, value, &previous)?
        } else {
            previous.loose_eq(value)
        };
        if !same {
            return Ok(true);
        }
    }
    Ok(stored.keys().any(|key| {
        let key = key_text(&key);
        !upsert.internal.contains(&key.as_str())
            && !upsert.attributes.iter().any(|declared| declared.key == key)
            && !updates.iter().any(|(updated, _)| *updated == key)
    }))
}

/// Names each operator `document` holds that names no attribute after the
/// key it is held under, as PHP's `Operator::extractOperators()` names the
/// very objects it extracts.
fn name_unnamed_operators_after_their_keys(document: &mut Document) {
    let keys: Vec<crate::value::ArrayKey> = document.keys().map(|key| key.to_owned()).collect();
    for key in keys {
        if let Some(Value::Ext(Ext::Operator(operator))) = document.as_array_mut().get_mut(&key)
            && (operator.attribute().is_empty() || operator.attribute() == "0")
        {
            operator.set_attribute(key_text(&key.as_ref()));
        }
    }
}

/// Adds `id` to the batch of `tenant`, keyed by the tenant's text (empty
/// for none), opening the batch on its first id.
fn push_id(batches: &mut Vec<(String, Value, Vec<String>)>, tenant: Value, id: &str) {
    let key = if matches!(tenant, Value::Null) { String::new() } else { to_text(&tenant) };
    match batches.iter_mut().find(|(batch, _, _)| *batch == key) {
        Some((_, _, ids)) => ids.push(id.to_owned()),
        None => batches.push((key, tenant, vec![id.to_owned()])),
    }
}

/// `ids` without repeats, in order (`array_values(array_unique($ids))`).
fn unique(ids: &[String]) -> Vec<String> {
    let mut seen: HashSet<&str> = HashSet::with_capacity(ids.len());
    ids.iter().filter(|id| seen.insert(id.as_str())).cloned().collect()
}

/// Whether an identity repeats (`count($identities) !== count(array_unique($identities))`).
fn has_duplicates(identities: &[String]) -> bool {
    let mut seen: HashSet<&str> = HashSet::with_capacity(identities.len());
    identities.iter().any(|identity| !seen.insert(identity.as_str()))
}

/// The event an upsert of `kind` hands the hooks in its transaction: for one
/// document, whether it was created; for a batch, which were created and
/// which updated. `created` is, for each document written, whether none was
/// stored under its id.
fn upserted(collection: &str, batch: &[Document], created: &[bool], kind: Event) -> Domain {
    if kind == Event::DocumentUpsert
        && let [document] = batch
    {
        return Domain::DocumentUpserted {
            collection: collection.to_owned(),
            document: document.clone(),
            created: created.first().copied().unwrap_or(false),
        };
    }
    let (mut created_ids, mut updated_ids) = (Vec::new(), Vec::new());
    for (document, created) in batch.iter().zip(created) {
        if *created {
            created_ids.push(document.id().to_owned());
        } else {
            updated_ids.push(document.id().to_owned());
        }
    }
    Domain::document_batch_upserted_ids(
        collection,
        created_ids.len() as i64,
        updated_ids.len() as i64,
        created_ids,
        updated_ids,
        batch.iter().zip(created).map(|(document, created)| Written::of(document, *created)).collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relationship::Relationship;

    /// PHP: `UpsertRaceTest`: a relationship an upsert leaves out keeps the id
    /// its locked row stores on the sides that store one, and is left out on
    /// the others.
    #[test]
    fn a_relationship_left_out_keeps_what_its_locked_row_stores() {
        let row =
            Document::from_pairs([("$id", Value::Str(Str::from("row"))), ("link", Value::Str(Str::from("stored")))])
                .unwrap();
        let cases = [
            (RelationshipType::OneToOne, false, RelationshipSide::Parent, true),
            (RelationshipType::OneToOne, false, RelationshipSide::Child, false),
            (RelationshipType::OneToOne, true, RelationshipSide::Child, true),
            (RelationshipType::OneToMany, true, RelationshipSide::Parent, false),
            (RelationshipType::OneToMany, true, RelationshipSide::Child, true),
            (RelationshipType::ManyToOne, true, RelationshipSide::Parent, true),
            (RelationshipType::ManyToOne, true, RelationshipSide::Child, false),
            (RelationshipType::ManyToMany, true, RelationshipSide::Parent, false),
            (RelationshipType::ManyToMany, true, RelationshipSide::Child, false),
        ];
        for (kind, two_way, side, kept) in cases {
            let attribute =
                Attribute::relationship("link", Relationship::new("other", kind).two_way(two_way), side).unwrap();
            let mut document = Document::empty();
            keep_stored_relationship(&mut document, &row, &attribute);
            let expected = kept.then(|| Value::Str(Str::from("stored")));
            assert_eq!(document.get("link").cloned(), expected, "{kind:?}, two-way {two_way}, {side:?}");
        }
    }
}
