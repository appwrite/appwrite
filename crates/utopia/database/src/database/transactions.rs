//! Transactions and the invalidation scope around them.
//!
//! PHP: `Trait\Transactions`. PHP keys the state of an open invalidation
//! scope by coroutine id; here it is a [`Context`] the outermost scope opens
//! for the future it runs ([`Inner::context`](super::Inner)), so nested
//! scopes of that future join it and other tasks never see it.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard};

use super::Database;
use super::documents::repeats;
use crate::cache::Tokens;
use crate::capability::Capability;
use crate::document::Document;
use crate::error::{Error, Kind, Mark, Result};
use crate::event::{Domain, Event};
use crate::hook::Lifecycle;
use crate::value::Value;

/// The state of an open invalidation scope: what its writes blocked and
/// purged, and what to announce and refill once it ends.
///
/// PHP: the `[$context]` entries of `$queryCacheMutations`,
/// `$documentCacheMutations`, `$documentCachePurges`,
/// `$documentCacheDefinitions`, `$afterCommit`, `$transactionWrites`,
/// `$transactionDefinitions` and `$definitionRefills`.
#[derive(Default)]
pub struct Context {
    state: Mutex<ContextState>,
}

impl std::fmt::Debug for Context {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Context").finish_non_exhaustive()
    }
}

/// The fields of a [`Context`].
#[derive(Default)]
pub(crate) struct ContextState {
    /// Set only after the observed write ran. A batch insert may not yet have a sequence.
    observed: Option<Value>,
    /// Query cache tombstones by collection key (`$queryCacheMutations`).
    pub(crate) query_cache_mutations: Tokens,
    /// Document cache tombstones by collection key (`$documentCacheMutations`).
    pub(crate) document_cache_mutations: Tokens,
    /// The written documents' keys and their collection keys
    /// (`$documentCachePurges`), each document key once.
    pub(crate) document_cache_purges: Vec<(String, String)>,
    /// The definition keys of the collections written, by collection key
    /// (`$documentCacheDefinitions`).
    pub(crate) document_cache_definitions: Vec<(String, String)>,
    /// What to run once the outermost transaction committed, in order
    /// (`$afterCommit`).
    pub(crate) after_commit: Vec<AfterCommit>,
    /// The (lower-cased) document keys written in the transaction, when the
    /// scope started it (`$transactionWrites`).
    pub(crate) transaction_writes: Option<HashSet<String>>,
    /// The collection definitions read in the transaction, by lower-cased
    /// document key and field (`$transactionDefinitions`).
    pub(crate) transaction_definitions: HashMap<String, HashMap<String, Document>>,
    /// The definitions to cache after commit, by lower-cased document key
    /// and field, in order (`$definitionRefills`).
    pub(crate) definition_refills: Vec<(String, String, Refill)>,
}

impl ContextState {
    /// Sets `key` to `value` in an ordered map (PHP's `$map[$key] = $value`).
    pub(crate) fn put(map: &mut Vec<(String, String)>, key: String, value: String) {
        match map.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = value,
            None => map.push((key, value)),
        }
    }

    /// The value of `key` in an ordered map.
    pub(crate) fn get<'a>(map: &'a [(String, String)], key: &str) -> Option<&'a str> {
        map.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

/// What runs once the outermost transaction committed (an `$afterCommit`
/// callback).
pub(crate) enum AfterCommit {
    /// A document purge to announce, also after a commit that could not be
    /// confirmed.
    Purge(PurgeEvent),
    /// A document update to hand to the hooks that waited for the commit, also after one that
    /// could not be confirmed.
    Update { tenant: Value, event: Box<Domain>, listeners: Vec<Arc<dyn Lifecycle>> },
    /// A callback run only after a confirmed commit.
    Confirmed(Box<dyn FnOnce() + Send + Sync>),
}

/// A document purge to announce once the outermost transaction committed,
/// under the tenant and the hook silences in force when it was written.
#[derive(Debug, Clone)]
pub(crate) struct PurgeEvent {
    /// The tenant then.
    pub(crate) tenant: Value,
    /// The named hooks silenced then.
    pub(crate) silenced: Vec<String>,
    /// The collection.
    pub(crate) collection: String,
    /// The document.
    pub(crate) id: String,
}

/// A collection definition to read (and so cache) again after commit,
/// under the settings in force when it was read in the transaction.
#[derive(Debug, Clone)]
pub(crate) struct Refill {
    /// The tenant.
    pub(crate) tenant: Value,
    /// Whether filtering was on.
    pub(crate) filtering: bool,
    /// The filters excluded.
    pub(crate) exclusions: Option<Arc<Vec<(String, bool)>>>,
    /// The collection id.
    pub(crate) id: String,
}

impl Context {
    /// Locks the state. Never held across an `.await`.
    pub(crate) fn state(&self) -> MutexGuard<'_, ContextState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn checkpoint(&self) -> (usize, Option<Value>) {
        let state = self.state();
        (state.after_commit.len(), state.observed.clone())
    }
}

/// Result of the outer transaction for a write that reached commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitOutcome {
    /// The adapter confirmed commit.
    Committed,
    /// The adapter did not confirm the commit or establish a rollback.
    Uncertain,
}

type Notify = dyn Fn(CommitOutcome, &Value) + Send + Sync;

pub(super) struct WriteObserver {
    collection: String,
    notify: Box<Notify>,
}

impl Database {
    /// Observe the target of a single write, once the outer transaction ends and
    /// before cache cleanup. A rolled-back write sends no confirmation. An
    /// UPDATE that stores the same values still counts if it commits.
    /// The sequence is null if the adapter returns it only on readback.
    pub async fn observe_document_commit<F: Future>(
        &self,
        collection: &str,
        notify: impl Fn(CommitOutcome, &Value) + Send + Sync + 'static,
        future: F,
    ) -> F::Output {
        let observer = WriteObserver { collection: collection.to_owned(), notify: Box::new(notify) };
        self.inner.write_observer.with(Some(Arc::new(observer)), future).await
    }

    pub(crate) fn observe_written(&self, collection: &str, document: &Document) {
        if let Some(observer) = self.inner.write_observer.get()
            && observer.collection == collection
            && let Some(context) = self.context()
        {
            context.state().observed = Some(document.sequence().cloned().unwrap_or(Value::Null));
        }
    }

    fn notify_commit(&self, sequence: Option<Value>, outcome: CommitOutcome) {
        if let Some(sequence) = sequence
            && let Some(observer) = self.inner.write_observer.get()
        {
            (observer.notify)(outcome, &sequence);
        }
    }

    /// The invalidation scope the current future runs in, if any.
    pub(crate) fn context(&self) -> Option<Arc<Context>> {
        self.inner.context.get()
    }

    /// Runs `callback` inside a transaction (`withTransaction()`): committed
    /// when it succeeds, rolled back when it fails, run again (up to twice)
    /// after a failure another attempt can clear. The document and query
    /// caches of what it wrote are invalidated once it ends.
    pub async fn with_transaction<T, F, Fut>(&self, callback: F) -> Result<T>
    where
        F: FnMut() -> Fut + Send,
        Fut: Future<Output = Result<T>> + Send,
        T: Send,
    {
        if let Some(parts) = self.mirror_parts() {
            return Box::pin(parts.source.with_transaction(callback)).await;
        }
        self.with_invalidation_scope(self.with_adapter_transaction(callback)).await
    }

    /// Runs a mutation with its query cache invalidation ordered around it
    /// (`withMutation()`): the collections it writes are blocked once the
    /// transaction started, and activated once the outer scope ends.
    pub(crate) async fn with_mutation<T, F, Fut>(
        &self,
        event: Event,
        data: &[crate::cache::Target],
        mut callback: F,
    ) -> Result<T>
    where
        F: FnMut() -> Fut + Send,
        Fut: Future<Output = Result<T>> + Send,
        T: Send,
    {
        self.with_invalidation_scope(self.with_adapter_transaction(|| {
            let blocked = self.block_mutation(event, data);
            let run = callback();
            async move {
                blocked.await?;
                run.await
            }
        }))
        .await
    }

    /// Runs `callback` in a savepoint of the open transaction, without
    /// retrying it (`withSavepoint()`, internal). When it fails, the
    /// savepoint is rolled back and `fallback`'s result returned, unless the
    /// failure is one the transaction retries.
    pub async fn with_savepoint<T, F, Fut, G, GFut>(&self, callback: F, fallback: G) -> Result<T>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T>>,
        G: FnOnce(Error) -> GFut,
        GFut: Future<Output = Result<T>>,
    {
        let context = self.context();
        let (queued, observed) = context.as_deref().map(Context::checkpoint).unwrap_or_default();
        let adapter = &self.inner.adapter;
        adapter.start_transaction().await?;
        match callback().await {
            Ok(result) => {
                adapter.commit_transaction().await?;
                Ok(result)
            }
            Err(error) => {
                let rolled_back = match adapter.rollback_transaction().await {
                    Ok(rolled_back) => rolled_back,
                    Err(_) => return Err(error),
                };
                if rolled_back && let Some(context) = &context {
                    let mut state = context.state();
                    state.after_commit.truncate(queued);
                    state.observed = observed;
                }
                if !rolled_back || adapter.is_retryable(&error) {
                    return Err(error);
                }
                fallback(error).await
            }
        }
    }

    /// Blocks the query cache of the collections a mutation writes, once per
    /// invalidation scope (`blockMutation()`).
    pub(crate) async fn block_mutation(&self, event: Event, data: &[crate::cache::Target]) -> Result<()> {
        let tokens = self.invalidation_tokens(event, data).await;
        let context = self.context();
        let pending: Tokens = match &context {
            Some(c) => {
                let state = c.state();
                tokens
                    .into_iter()
                    .filter(|(k, _)| ContextState::get(&state.query_cache_mutations, k).is_none())
                    .collect()
            }
            None => tokens,
        };
        self.block_invalidation(&pending).await?;
        if let Some(c) = &context {
            let mut state = c.state();
            for (key, token) in pending {
                ContextState::put(&mut state.query_cache_mutations, key, token);
            }
        }
        Ok(())
    }

    /// Runs `callback` in an adapter transaction, dropping what every
    /// attempt the adapter rolls back queued to run after commit
    /// (`withAdapterTransaction()`).
    pub(crate) async fn with_adapter_transaction<T, F, Fut>(&self, mut callback: F) -> Result<T>
    where
        F: FnMut() -> Fut + Send,
        Fut: Future<Output = Result<T>> + Send,
        T: Send,
    {
        let context = self.context();
        let (queued, observed) = context.as_deref().map(Context::checkpoint).unwrap_or_default();
        let discard = || {
            if let Some(context) = &context {
                let mut state = context.state();
                state.after_commit.truncate(queued);
                state.observed.clone_from(&observed);
            }
        };
        let returned = std::sync::atomic::AtomicBool::new(false);
        let adapter = self.inner.adapter.clone();
        let notify = |confirmed| {
            let sequence = context.as_ref().and_then(|c| c.state().observed.take());
            self.notify_commit(sequence, if confirmed { CommitOutcome::Committed } else { CommitOutcome::Uncertain });
        };
        let result = crate::adapter::with_commit_observer(adapter.as_ref(), &notify, || {
            returned.store(false, std::sync::atomic::Ordering::SeqCst);
            discard();
            // Boxed: the callback's future can be large (a transaction's
            // writes, each through the hooks), and every layer below (the
            // attempts, the transaction scope) would otherwise keep it, and
            // the temporaries of polling it, inline. Unoptimized builds
            // reserve stack for each copy, which overflowed a worker's stack
            // with a transaction nested in another.
            let run = Box::pin(callback());
            let returned = &returned;
            async move {
                let value = run.await?;
                returned.store(true, std::sync::atomic::Ordering::SeqCst);
                Ok(value)
            }
        })
        .await;
        match result {
            Ok(value) => Ok(value),
            Err(mut error) => {
                if returned.load(std::sync::atomic::Ordering::SeqCst) && error.kind() == Kind::Unconfirmed {
                    error.mark(Mark::UnconfirmedCommit);
                } else if self.inner.adapter.supports(Capability::TransactionNested) {
                    discard();
                }
                error.mark(Mark::Transaction);
                Err(error)
            }
        }
    }

    /// Runs everything queued to run after commit, even after a purge
    /// announcement fails, returning the first failure (`runAfterCommit()`).
    /// `confirmed` is false after a commit that could not be confirmed, or
    /// one of a transaction begun on the adapter, whose commit is not seen.
    async fn run_after_commit(&self, queued: Vec<AfterCommit>, confirmed: bool) -> Option<Error> {
        let mut failure = None;
        for callback in queued {
            let event = match callback {
                AfterCommit::Purge(event) => event,
                AfterCommit::Update { tenant, event, listeners } => {
                    if let Err(e) = self.with_tenant(tenant, self.dispatch(&event, &listeners)).await {
                        failure.get_or_insert(e);
                    }
                    continue;
                }
                AfterCommit::Confirmed(callback) => {
                    if confirmed {
                        callback();
                    }
                    continue;
                }
            };
            let announce = async {
                let listeners = self.listens(Event::DocumentPurge);
                let purged = Domain::DocumentPurged { collection: event.collection.clone(), id: event.id.clone() };
                self.dispatch_propagating(&purged, &listeners).await
            };
            let result = if event.silenced.is_empty() {
                self.with_tenant(event.tenant.clone(), announce).await
            } else {
                self.with_tenant(event.tenant.clone(), self.silent_hooks(&event.silenced, announce)).await
            };
            if let Err(e) = result {
                failure.get_or_insert(e);
            }
        }
        failure
    }

    /// Runs `future` in an invalidation scope (`withInvalidationScope()`):
    /// the outermost one, once `future` ends, purges every written document
    /// again, activates the document and query cache tombstones its writes
    /// blocked, and runs what was queued to run after commit (after a
    /// commit, or a commit that could not be confirmed). A failure after a
    /// commit is marked as one ([`Database::failed_after_commit`]).
    pub(crate) async fn with_invalidation_scope<T, F>(&self, future: F) -> Result<T>
    where
        F: Future<Output = Result<T>>,
    {
        // Boxed: inline, unoptimized builds copy the future into every layer around it.
        self.with_decoded_reads(Box::pin(self.invalidation_scope(future))).await
    }

    /// Runs what a write does, in a filter too (`withDecodedReads()`): a write encodes what it
    /// read, so it reads decoded values, and the document the filter runs for is not cached.
    pub(crate) async fn with_decoded_reads<F: Future + Unpin>(&self, future: F) -> F::Output {
        let toggles = &self.inner.toggles;
        let Some(encrypted) = toggles.deferral.get() else { return future.await };
        encrypted.prevent_caching();
        toggles.deferral.with(None, toggles.read_as_stored.with(Some(encrypted), future)).await
    }

    async fn invalidation_scope<T, F>(&self, future: F) -> Result<T>
    where
        F: Future<Output = Result<T>>,
    {
        if self.context().is_some() {
            return future.await;
        }
        let context = Arc::new(Context::default());
        if !self.inner.adapter.in_transaction() {
            context.state().transaction_writes = Some(HashSet::new());
        }
        let result = self.inner.context.with(Some(context.clone()), future).await;
        let mut state = std::mem::take(&mut *context.state());
        match result {
            Err(mut error) => {
                let unconfirmed = error.take_mark(Mark::UnconfirmedCommit);
                let queued = if unconfirmed {
                    if state.transaction_writes.is_some() {
                        self.notify_commit(state.observed, CommitOutcome::Uncertain);
                    }
                    // Answers once: a later transaction rethrowing it counts as rolled back.
                    state.after_commit
                } else {
                    Vec::new()
                };
                let unpurged =
                    self.purge_written_documents(&state.document_cache_purges, &state.document_cache_definitions).await;
                // Without a transaction a write that failed may be stored all the same.
                if let Some(unpurged) = unpurged {
                    repeats::repeat(unpurged.purges);
                }
                let _ = self
                    .activate_document_invalidation(&state.document_cache_mutations, &state.document_cache_definitions)
                    .await;
                let _ = self.activate_invalidation(&state.query_cache_mutations).await;
                let _ = self.run_after_commit(queued, false).await;
                Err(error)
            }
            Ok(value) => {
                // Direct adapters have no explicit commit call.
                if state.transaction_writes.is_some() {
                    self.notify_commit(state.observed.take(), CommitOutcome::Committed);
                }
                self.invalidate_committed(&state).await;
                let confirmed = !self.inner.adapter.in_transaction();
                if let Some(mut failure) = self.run_after_commit(state.after_commit, confirmed).await {
                    failure.mark(Mark::Committed);
                    return Err(failure);
                }
                self.cache_transaction_definitions(state.definition_refills).await;
                Ok(value)
            }
        }
    }

    /// Invalidates the cache for writes that have committed
    /// (`invalidateCommitted()`). The writes are stored whatever the cache
    /// answers, and each step that cannot be confirmed leaves the cache
    /// fail-closed: a tombstone left in place lapses into a new epoch, never
    /// back to the old one. A failure is logged, as returning it would
    /// report a stored write as failed. A document that keeps its entry is
    /// purged again in the background ([`repeats::repeat`]).
    async fn invalidate_committed(&self, state: &ContextState) {
        let purged =
            match self.purge_written_documents(&state.document_cache_purges, &state.document_cache_definitions).await {
                Some(unpurged) => {
                    repeats::repeat(unpurged.purges);
                    Err(unpurged.error)
                }
                None => Ok(()),
            };
        let steps = [
            purged,
            self.activate_document_invalidation(&state.document_cache_mutations, &state.document_cache_definitions)
                .await,
            self.activate_invalidation(&state.query_cache_mutations).await,
        ];
        for step in steps {
            if let Err(error) = step {
                super::warning(format!("Warning: Failed to invalidate the cache after a commit: {}", error.message()));
            }
        }
    }

    /// Queues the definition of collection `id`, read in the transaction, to
    /// be read and cached again after commit (`queueDefinitionRefill()`).
    pub(crate) fn queue_definition_refill(&self, definition_key: &str, field: &str, id: &str) {
        let Some(context) = self.context() else { return };
        let refill = Refill {
            tenant: self.inner.adapter.tenant(),
            filtering: self.is_filtering(),
            exclusions: self.filter_exclusions(),
            id: id.to_owned(),
        };
        let mut state = context.state();
        match state.definition_refills.iter_mut().find(|(k, f, _)| k == definition_key && f == field) {
            Some(entry) => entry.2 = refill,
            // PHP nests fields under their definition key: a new field of a
            // known key runs after that key's other fields.
            None => {
                let at = state
                    .definition_refills
                    .iter()
                    .rposition(|(k, _, _)| k == definition_key)
                    .map_or(state.definition_refills.len(), |i| i + 1);
                state.definition_refills.insert(at, (definition_key.to_owned(), field.to_owned(), refill));
            }
        }
    }

    /// Reads (and so caches) each queued definition after commit
    /// (`cacheTransactionDefinitions()`); stops once fills fail, or after a
    /// read served by a replica.
    async fn cache_transaction_definitions(&self, refills: Vec<(String, String, Refill)>) {
        for (_, _, refill) in refills {
            if self.settings().definition_fills_fail {
                return;
            }
            let read = self.with_tenant(
                refill.tenant.clone(),
                self.inner.toggles.filtering.with(
                    refill.filtering,
                    self.inner.toggles.filter_exclusions.with(
                        refill.exclusions.clone(),
                        self.silent(self.get_document(super::METADATA, &refill.id, Vec::new(), false)),
                    ),
                ),
            );
            if let Err(e) = read.await {
                super::warning(format!("Warning: Failed to cache collection definition after commit: {}", e.message()));
            }
            if self.is_read_from_replica() {
                self.settings().definition_fills_fail = true;
            }
        }
    }

    /// Whether `error` was raised after its outermost transaction committed
    /// (`failedAfterCommit()`).
    pub fn failed_after_commit(&self, error: &Error) -> bool {
        error.is_marked(Mark::Committed)
    }

    /// Whether the writes `error` reports on may be stored
    /// (`mayHaveCommitted()`): an unconfirmed commit, or a failure after
    /// commit.
    pub(crate) fn may_have_committed(&self, error: &Error) -> bool {
        error.kind() == Kind::Unconfirmed || self.failed_after_commit(error)
    }

    /// Whether an adapter transaction let `error` through although it
    /// retries such a failure (`retriedByTransaction()`).
    pub(crate) fn retried_by_transaction(&self, error: &Error) -> bool {
        error.is_marked(Mark::Transaction) && self.inner.adapter.is_retryable(error)
    }
}
