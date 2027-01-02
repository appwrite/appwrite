//! Committing a transaction's staged operations (the commit of `Transactions\Update::action()`):
//! replay single writes, bulk creates and upserts, and ID-filtered updates and deletes
//! in order as the caller, in one database transaction. The first mutation of each row
//! uses its staging timestamp. Later writes see the prior result. A delete
//! clears that state. Unsupported plans are left to PHP before the transaction is claimed.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, RandomState};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use bytes::Bytes;
use php_std::datetime::{DateTime, TzInfo};
use php_std::json::Flags;
use utopia_database::database::BATCH_SIZE;
use utopia_database::database::readback::{Snapshot, capture, capture_create, capture_update, capture_update_row};
use utopia_database::value::{ArrayKey, Str};
use utopia_database::{Array, Database, Document, Kind, PermissionType, Query, Value};

use appwrite_core::database::documents::sequence_text;
use appwrite_core::platform::Emission;
use appwrite_core::{Error, ErrorType, Result};

use crate::Api;
use crate::api::Parents;
use crate::transaction::{fields, text};
use crate::unported::Unported;
use crate::write::{database_context_of, has_operator};

/// What `stripResponseMetadata()` removes from a staged document.
const METADATA: [&str; 4] = ["$databaseId", "$collectionId", "$tableId", "$sequence"];

enum Action {
    Create,
    BulkCreate(Vec<Document>),
    BulkUpsert(Vec<Document>),
    BulkUpdate(Vec<Query>),
    BulkDelete(Vec<Query>),
    Update,
    Upsert,
    Change { increase: bool, attribute: String, value: Value, bound: Option<Value> },
    Delete,
}

impl Action {
    fn bulk(&self) -> bool {
        matches!(self, Self::BulkCreate(_) | Self::BulkUpsert(_) | Self::BulkUpdate(_) | Self::BulkDelete(_))
    }

    fn event(&self) -> &'static str {
        match self {
            Self::Create | Self::BulkCreate(_) => "create",
            Self::Update | Self::BulkUpdate(_) | Self::Upsert | Self::Change { .. } => "update",
            Self::BulkUpsert(_) => "upsert",
            Self::Delete | Self::BulkDelete(_) => "delete",
        }
    }
}

/// Staging and commit can use different APIs. Prefer the committing API's field
/// name and accept the other spelling, as TransactionState::attributeOf does.
fn change(api: Api, data: &Array, increase: bool) -> Option<Action> {
    let (primary, fallback) = match api {
        Api::Collections | Api::Documents | Api::Vectors => ("attribute", "column"),
        Api::Tables => ("column", "attribute"),
    };
    let get = |key: &str| data.get_str(key).filter(|v| !matches!(v, Value::Null));
    let Value::Str(name) = get(primary).or_else(|| get(fallback))? else { return None };
    let attribute = name.as_str()?.to_owned();
    let value = get("value").cloned().unwrap_or(Value::Int(1));
    let bound = get(if increase { "max" } else { "min" }).cloned();
    if attribute.is_empty()
        || crate::transaction::counter_amount(&value).is_none()
        || !matches!(bound, None | Some(Value::Int(_) | Value::Float(_)))
    {
        return None;
    }
    Some(Action::Change { increase, attribute, value, bound })
}

struct Operation {
    action: Action,
    document_id: String,
    data: Array,
    created_at: DateTime,
    /// The index of the operation's collection in [`Plan::collections`].
    collection: usize,
}

impl Operation {
    /// The pre-image is checked only on the first write to this row in the transaction.
    fn record_bulk_write(
        &self,
        state: &mut ReplayState<'_>,
        keep_documents: bool,
        document: &Document,
        old: Option<Document>,
    ) -> utopia_database::Result<()> {
        let key = (self.collection, Cow::Owned(document.id().to_owned()));
        if let Some(old) = old
            && !state.contains_key(&key)
        {
            check_timestamp(&old, &self.created_at)?;
        }
        state.insert(key, if keep_documents { document.clone() } else { Document::empty() });
        Ok(())
    }

    /// A dependent upsert overlays the previous write result, preserving its id.
    /// Strip response metadata after merging so it cannot re-enter the write.
    fn document(&self, prior: Option<Document>) -> utopia_database::Result<Document> {
        let mut data = self.data.clone();
        let id = ArrayKey::normalize(Str::from("$id"));
        if let Some(mut previous) = prior {
            data.remove(&id);
            previous.set_many(data)?;
            data = previous.into_array();
        } else if matches!(self.action, Action::Create | Action::Upsert) && self.document_id != "0" {
            // PHP takes the ID "0" for none.
            data.set(id, Value::from(self.document_id.as_str()));
        }
        for key in METADATA {
            data.remove(&ArrayKey::normalize(Str::from(key)));
        }
        Document::new(data)
    }
}

/// The staged operations of a transaction that this port replays.
pub(crate) struct Plan {
    pub database: Document,
    collections: Vec<Parents>,
    operations: Vec<Operation>,
}

impl Plan {
    pub fn needs_upserts(&self) -> bool {
        self.operations.iter().any(|op| matches!(op.action, Action::Upsert | Action::BulkUpsert(_)))
    }

    /// The operation whose row is read back after the commit: a random one of the single writes
    /// that leave their row as the transaction commits it. Bulk writes and deletes have none.
    pub fn readback(&self) -> Option<usize> {
        let mut written = HashSet::new();
        let mut bulk = HashSet::new();
        let mut last = Vec::new();
        for (index, operation) in self.operations.iter().enumerate().rev() {
            if let Action::BulkCreate(documents) | Action::BulkUpsert(documents) = &operation.action {
                written.extend(documents.iter().map(|document| (operation.collection, document.id())));
            } else if operation.action.bulk() {
                // Its queries may match any row of the collection written before it.
                bulk.insert(operation.collection);
            } else if written.insert((operation.collection, operation.document_id.as_str()))
                && !bulk.contains(&operation.collection)
                && !matches!(operation.action, Action::Delete)
            {
                last.push(index);
            }
        }
        let random = RandomState::new().hash_one(last.len()) as usize;
        last.get(random.checked_rem(last.len())?).copied()
    }

    /// The table and ID of the row `operation` creates or upserts.
    pub fn created(&self, operation: usize) -> Option<(&str, &str)> {
        let operation = &self.operations[operation];
        matches!(operation.action, Action::Create | Action::Upsert)
            .then(|| (self.collections[operation.collection].table.as_str(), operation.document_id.as_str()))
    }
}

/// Decline unsupported operations before the claim, including permission changes
/// requiring list-cache purges, operators, relationships and multiple databases.
pub(crate) async fn plan(db: &Database, api: Api, logs: &[Document]) -> Result<Option<Plan>> {
    let mut database: Option<(String, Document)> = None;
    let mut collections: Vec<(String, Parents)> = Vec::new();
    let mut operations = Vec::new();

    for log in logs {
        let mut data = match log.get("data") {
            Some(value) => match fields(value) {
                Some(data) => data,
                None => return Ok(None),
            },
            None => Array::new(),
        };
        let name = text(log.get("action"));
        let action = match name.as_str() {
            "create" => Action::Create,
            "bulkCreate" | "bulkUpsert" => {
                if !data.is_list() || data.is_empty() || has_operator(&php_std::Value::Array(data.clone()).to_json()) {
                    return Ok(None);
                }
                let upsert = name == "bulkUpsert";
                let mut ids = HashSet::new();
                let mut documents = Vec::with_capacity(data.len());
                for item in data.values() {
                    let Some(document) = fields(item).and_then(|row| Document::new(row).ok()) else {
                        return Ok(None);
                    };
                    if document.id().is_empty() || document.id() == "unique()" {
                        return Ok(None);
                    }
                    if upsert
                        && (document.id() == "0"
                            || document.has("$permissions")
                            || !ids.insert(document.id().to_owned()))
                    {
                        return Ok(None);
                    }
                    documents.push(document);
                }
                data = Array::new();
                if upsert { Action::BulkUpsert(documents) } else { Action::BulkCreate(documents) }
            }
            "update" => Action::Update,
            "upsert" => Action::Upsert,
            "increment" | "decrement" => {
                let Some(change) = change(api, &data, name == "increment") else { return Ok(None) };
                change
            }
            "bulkUpdate" | "bulkDelete" => {
                // Never turn a missing or unrecognized filter into an unrestricted write.
                let Some(Value::Array(filters)) = data.get_str("queries") else { return Ok(None) };
                if !filters.is_list() || filters.len() != 1 {
                    return Ok(None);
                }
                let Some(Value::Str(filter)) = filters.values().next() else { return Ok(None) };
                let Ok(query) = Query::parse_bytes(filter.as_bytes(), false) else { return Ok(None) };
                if query.method() != utopia_query::Method::Equal
                    || query.attribute() != "$id"
                    || query.values().is_empty()
                    || query.values().len() > BATCH_SIZE as usize
                    || !query.values().values().all(|v| matches!(v, utopia_query::Value::Str(id) if !id.is_empty()))
                {
                    return Ok(None);
                }
                let queries = vec![query, Query::limit(BATCH_SIZE)];
                if name == "bulkUpdate" {
                    let Some(patch) = data.get_str("data").and_then(fields) else { return Ok(None) };
                    let json = php_std::Value::Array(patch.clone()).to_json();
                    let Some(attributes) = json.as_object() else { return Ok(None) };
                    if attributes.is_empty() || attributes.keys().any(|key| key.starts_with('$')) || has_operator(&json)
                    {
                        return Ok(None);
                    }
                    data = patch;
                    Action::BulkUpdate(queries)
                } else {
                    data = Array::new();
                    Action::BulkDelete(queries)
                }
            }
            "delete" => Action::Delete,
            _ => return Ok(None),
        };
        let document_id = text(log.get("documentId"));
        let bulk = action.bulk();
        if document_id.is_empty() != bulk {
            return Ok(None);
        }
        if !bulk && !matches!(action, Action::Delete) {
            let json = php_std::Value::Array(data.clone()).to_json();
            if has_operator(&json)
                || (matches!(action, Action::Update | Action::Upsert) && data.get_str("$permissions").is_some())
            {
                return Ok(None);
            }
        }
        let Ok(created_at) = DateTime::new(text(log.get("$createdAt")).as_bytes(), None, &TzInfo::utc()) else {
            return Ok(None);
        };

        let database_sequence = text(log.get("databaseInternalId"));
        let owner = match &database {
            Some((sequence, document)) if *sequence == database_sequence => document.clone(),
            Some(_) => return Ok(None),
            None => {
                let found = find(db, "databases", &database_sequence).await?;
                if found.is_empty() {
                    return Ok(None);
                }
                database = Some((database_sequence.clone(), found.clone()));
                found
            }
        };
        let collection_sequence = text(log.get("collectionInternalId"));
        let index = match collections.iter().position(|(sequence, _)| *sequence == collection_sequence) {
            Some(index) => index,
            None => {
                let catalog = format!("database_{database_sequence}");
                let found = find(db, &catalog, &collection_sequence).await?;
                if found.is_empty() {
                    return Ok(None);
                }
                // The collection read whole, with its attributes.
                let collection =
                    db.authorization().skip(db.get_document(&catalog, found.id(), Vec::new(), false)).await?;
                let table = format!("{catalog}_collection_{}", sequence_text(&collection));
                let parents = Parents { database: owner, collection, table };
                if parents.has_relationships() {
                    return Ok(None);
                }
                collections.push((collection_sequence, parents));
                collections.len() - 1
            }
        };
        operations.push(Operation { action, document_id, data, created_at, collection: index });
    }

    let Some((_, database)) = database else { return Ok(None) };
    Ok(Some(Plan { database, collections: collections.into_iter().map(|(_, parents)| parents).collect(), operations }))
}

/// Why [`plan`] declines `logs`: staged updates or upserts that set permissions, single or in bulk,
/// are told apart.
pub(crate) fn refused(logs: &[Document]) -> Unported {
    let sets = |row: Array| row.get_str("$permissions").is_some();
    let permissions = |log: &Document| {
        let Some(data) = log.get("data").and_then(fields) else { return false };
        match text(log.get("action")).as_str() {
            "update" | "upsert" => sets(data),
            "bulkUpsert" => data.values().filter_map(fields).any(sets),
            "bulkUpdate" => data.get_str("data").and_then(fields).is_some_and(sets),
            _ => false,
        }
    };
    if logs.iter().any(permissions) { Unported::TransactionPermissions } else { Unported::Transaction }
}

/// The document of `collection` whose `$sequence` is `sequence`, read without authorization.
async fn find(db: &Database, collection: &str, sequence: &str) -> Result<Document> {
    let queries = vec![Query::equal("$sequence", [sequence.to_owned()]), Query::limit(1)];
    let found = db.authorization().skip(db.find(collection, queries, PermissionType::Read)).await?;
    Ok(found.into_iter().next().unwrap_or_default())
}

type ReplayState<'a> = HashMap<(usize, Cow<'a, str>), Document>;

/// Apply a staged bulk upsert to the results of preceding writes. Do not mark
/// independent rows as dependent until the database reports an actual write.
fn merge_upserts(
    collection: usize,
    documents: &mut [Document],
    state: &ReplayState<'_>,
) -> utopia_database::Result<()> {
    for document in documents {
        for key in METADATA {
            document.remove(key);
        }
        let key = (collection, Cow::Borrowed(document.id()));
        if let Some(previous) = state.get(&key) {
            let mut merged = previous.clone();
            document.remove("$id");
            merged.set_many(document.array_copy())?;
            for key in METADATA {
                merged.remove(key);
            }
            *document = merged;
        }
    }
    Ok(())
}

/// A single timestamp on the entire batch would reject earlier writes in this
/// transaction. Compare each independent row's pre-image instead, before commit.
fn check_timestamp(old: &Document, staged: &DateTime) -> utopia_database::Result<()> {
    let updated = DateTime::new(old.updated_at().unwrap_or("now").as_bytes(), None, &TzInfo::utc())
        .map_err(|error| utopia_database::Error::new(Kind::DateMalformedString, error.message()))?;
    if &updated > staged {
        return Err(utopia_database::Error::new(Kind::Conflict, "Document was updated after the request timestamp"));
    }
    Ok(())
}

/// Only a successful transaction attempt returns its write count and ordered events.
/// A snapshot preserves a bulk write or delete. Other events read the committed row.
pub(crate) struct Replayed {
    pub writes: i64,
    events: Vec<(usize, Option<Document>)>,
    /// The row to read back, as the committed attempt wrote it.
    pub snapshot: Option<Snapshot>,
}

/// A replay that failed: the error, and the document it was working on.
pub(crate) struct Failure<'a> {
    error: Box<utopia_database::Error>,
    operation: Option<&'a Operation>,
    missing_field: bool,
}

impl Failure<'_> {
    /// Whether the commit's result is unknown.
    pub fn unconfirmed(&self) -> bool {
        std::iter::successors(Some(&*self.error), |error| error.previous()).any(|e| e.kind() == Kind::Unconfirmed)
    }

    /// What a commit refused as a conflict ran into. `None` for any other failure.
    pub fn conflict(&self) -> Option<&'static str> {
        if self.error.is_a(Kind::Duplicate) {
            Some("duplicate")
        } else if self.error.is_a(Kind::Conflict) {
            Some("changed")
        } else {
            None
        }
    }
}

/// Run an upsert, or the create of the row `create` names. With a `slot`, keep the image it wrote
/// there.
async fn insert(
    slot: Option<&mut Option<Snapshot>>,
    write: impl Future<Output = utopia_database::Result<Document>>,
    create: Option<(&str, &str)>,
) -> utopia_database::Result<Document> {
    let Some(slot) = slot else { return write.await };
    let write = Box::pin(write);
    let (result, snapshot) = match create {
        Some((table, id)) => capture_create(table, id, write).await,
        None => capture(write).await,
    };
    *slot = snapshot;
    result
}

/// Run an update. With a `slot`, keep the image it wrote and the row it locked there.
async fn update(
    slot: Option<&mut Option<Snapshot>>,
    write: impl Future<Output = utopia_database::Result<Document>>,
    row: Option<(&str, &str)>,
) -> utopia_database::Result<Document> {
    let Some(slot) = slot else { return write.await };
    let write = Box::pin(write);
    let (result, snapshot) = match row {
        Some((table, id)) => capture_update_row(table, id, write).await,
        None => capture_update(write).await,
    };
    *slot = snapshot;
    result
}

/// [`Database::with_transaction`], whose result stands when an error is raised after its commit:
/// that error is only logged.
pub(crate) async fn with_transaction<T, F, Fut>(db: &Database, mut callback: F) -> utopia_database::Result<T>
where
    F: FnMut() -> Fut + Send,
    Fut: Future<Output = utopia_database::Result<T>> + Send,
    T: Send,
{
    let kept = Mutex::new(None);
    let keep = |value| *kept.lock().unwrap_or_else(PoisonError::into_inner) = value;
    let outcome = db
        .with_transaction(|| {
            // Each attempt starts over.
            keep(None);
            let run = callback();
            let keep = &keep;
            async move {
                keep(Some(run.await?));
                Ok(())
            }
        })
        .await;
    let result = kept.lock().unwrap_or_else(PoisonError::into_inner).take();
    match (outcome, result) {
        (Ok(()), result) => Ok(result.expect("a committed transaction has a result")),
        (Err(error), Some(result)) if db.failed_after_commit(&error) => {
            tracing::error!(kind = ?error.kind(), "a transaction committed, but a hook after its commit failed");
            Ok(result)
        }
        (Err(error), _) => Err(error),
    }
}

/// The operations of the plan, in one transaction as the caller. `readback` is the operation
/// whose row is kept to be read back.
pub(crate) async fn replay<'a>(
    db: &Database,
    api: Api,
    plan: &'a Plan,
    readback: Option<usize>,
) -> std::result::Result<Replayed, Failure<'a>> {
    let current = AtomicUsize::new(usize::MAX);
    let missing_field = AtomicBool::new(false);
    let keep_documents = plan.needs_upserts();
    let outcome = with_transaction(db, || {
        let (current, missing_field) = (&current, &missing_field);
        async move {
            // Rebuild state on every retry. Only upserts need the previous document.
            current.store(usize::MAX, Ordering::Relaxed);
            missing_field.store(false, Ordering::Relaxed);
            let mut state = ReplayState::new();
            let mut events = Vec::with_capacity(plan.operations.len());
            let mut writes = 0;
            let mut snapshot = None;
            for (index, operation) in plan.operations.iter().enumerate() {
                current.store(index, Ordering::Relaxed);
                let table = &plan.collections[operation.collection].table;
                let id = operation.document_id.as_str();
                let key = (operation.collection, Cow::Borrowed(id));
                let prior = state.remove(&key);
                let dependent = prior.is_some();
                let stamp =
                    (!dependent || matches!(operation.action, Action::Create)).then(|| operation.created_at.clone());
                let slot = (readback == Some(index)).then_some(&mut snapshot);
                let written = match &operation.action {
                    Action::BulkCreate(documents) | Action::BulkUpsert(documents) => {
                        let upsert = matches!(operation.action, Action::BulkUpsert(_));
                        let mut documents = documents.clone();
                        if upsert {
                            merge_upserts(operation.collection, &mut documents, &state)?;
                        }
                        let mut collect = |(document, old): (Document, Option<Document>)| {
                            operation.record_bulk_write(&mut state, keep_documents, &document, old)?;
                            events.push((index, Some(document)));
                            Ok(())
                        };
                        writes += if upsert {
                            let write = db.upsert_documents(table, documents, BATCH_SIZE, Some(&mut collect), None);
                            db.with_request_timestamp(None, write).await?
                        } else {
                            let write = db.create_documents(table, documents, BATCH_SIZE, Some(&mut collect));
                            db.with_request_timestamp(stamp, write).await?
                        };
                        continue;
                    }
                    Action::BulkUpdate(queries) => {
                        let mut collect = |(document, old): (Document, Option<Document>)| {
                            operation.record_bulk_write(&mut state, keep_documents, &document, old)?;
                            events.push((index, Some(document)));
                            Ok(())
                        };
                        let patch = operation.document(None)?;
                        let update = db.update_documents(table, patch, queries.clone(), BATCH_SIZE, Some(&mut collect));
                        writes += db.with_request_timestamp(None, update).await?;
                        continue;
                    }
                    Action::BulkDelete(queries) => {
                        // The batch re-read locks matching rows until replay finishes.
                        // A stale snapshot aborts the entire transaction, including this delete.
                        let mut deleted = |document: Document| {
                            let key = (operation.collection, Cow::Owned(document.id().to_owned()));
                            if state.remove(&key).is_none() {
                                check_timestamp(&document, &operation.created_at)?;
                            }
                            events.push((index, Some(document)));
                            Ok(())
                        };
                        let delete = db.delete_documents(table, queries.clone(), BATCH_SIZE, Some(&mut deleted));
                        writes += db.with_request_timestamp(None, delete).await?;
                        continue;
                    }
                    Action::Create => {
                        let create = db.create_document(table, operation.document(None)?);
                        insert(slot, db.with_request_timestamp(stamp, create), Some((table.as_str(), id))).await?
                    }
                    Action::Update => {
                        let write = db.update_document(table, id, operation.document(None)?);
                        // As a single PATCH does, compare the grant rows of a table's row too.
                        let row = (api == Api::Tables).then_some((table.as_str(), id));
                        let document = update(slot, db.with_request_timestamp(stamp, write), row).await?;
                        if document.is_empty() && !dependent {
                            return Err(utopia_database::Error::new(Kind::NotFound, ""));
                        }
                        document
                    }
                    Action::Upsert => {
                        let document = operation.document(prior)?;
                        let merged = dependent.then(|| document.clone());
                        let upsert = db.upsert_document(table, document);
                        let written = insert(slot, db.with_request_timestamp(stamp, upsert), None).await?;
                        if written.is_empty() {
                            // An empty result does not replace the merged document.
                            if let Some(merged) = merged {
                                state.insert(key, merged);
                            }
                            writes += 1;
                            events.push((index, None));
                            continue;
                        }
                        written
                    }
                    Action::Change { increase, attribute, value, bound } => {
                        let change = async {
                            if *increase {
                                db.increase_document_attribute(table, id, attribute, value.clone(), bound.clone()).await
                            } else {
                                db.decrease_document_attribute(table, id, attribute, value.clone(), bound.clone()).await
                            }
                        };
                        let result = update(slot, db.with_request_timestamp(stamp, change), None).await;
                        // Both the field and the document can be missing. Check visibility as
                        // the caller while earlier operations are still in the transaction.
                        if result.as_ref().is_err_and(|e| e.is_a(Kind::NotFound))
                            && !db.get_document(table, id, Vec::new(), false).await?.is_empty()
                        {
                            missing_field.store(true, Ordering::Relaxed);
                        }
                        result?
                    }
                    Action::Delete => {
                        // Lock the event snapshot until deletion. Only this read is internal.
                        let read = db.get_document(table, id, Vec::new(), true);
                        let stored = db.authorization().skip(read).await?;
                        let done = db.with_request_timestamp(stamp, db.delete_document(table, id)).await?;
                        if !done && !dependent {
                            return Err(utopia_database::Error::new(Kind::NotFound, ""));
                        }
                        writes += 1;
                        if !stored.is_empty() {
                            events.push((index, Some(stored)));
                        }
                        continue;
                    }
                };
                let key = if id == "0" && !dependent {
                    (operation.collection, Cow::Owned(written.id().to_owned()))
                } else {
                    key
                };
                state.insert(key, if keep_documents { written } else { Document::empty() });
                writes += 1;
                events.push((index, None));
            }
            Ok(Replayed { writes, events, snapshot })
        }
    })
    .await;
    match outcome {
        Ok(done) => Ok(done),
        Err(error) => Err(Failure {
            error: Box::new(error),
            operation: plan.operations.get(current.into_inner()),
            missing_field: missing_field.into_inner(),
        }),
    }
}

/// A transaction whose connection was lost before its commit: nothing of it is stored. An
/// unconfirmed commit is not one.
fn lost_before_commit(error: &utopia_database::Error) -> bool {
    let chain = || std::iter::successors(Some(error), |error| error.previous());
    error.is_a(Kind::Transaction)
        && !chain().any(|error| error.is_a(Kind::Unconfirmed))
        && chain().any(utopia_database::connection::is_lost)
}

/// Map a failed replay to the committing API's document and numeric errors.
pub(crate) fn refusal(api: Api, failure: Failure<'_>) -> Error {
    let Failure { error, operation, missing_field } = failure;
    let change = operation.and_then(|op| match &op.action {
        Action::Change { attribute, value, .. } => Some((attribute.as_str(), value)),
        _ => None,
    });
    let error = *error;
    let message = error.message().to_owned();
    if lost_before_commit(&error) {
        return Error::lost_before_commit(message);
    }
    if error.is_a(Kind::NotFound) {
        if missing_field && let Some((attribute, _)) = change {
            let kind = if api == Api::Tables { ErrorType::ColumnNotFound } else { ErrorType::AttributeNotFound };
            return Error::with_params(kind, &[attribute]);
        }
        return api.not_found(operation.map_or("unknown", |op| op.document_id.as_str()));
    }
    if error.is_a(Kind::Duplicate) || error.is_a(Kind::Conflict) {
        return Error::new(ErrorType::TransactionConflict);
    }
    if error.is_a(Kind::Restricted) {
        let kind =
            if api == Api::Tables { ErrorType::RowDeleteRestricted } else { ErrorType::DocumentDeleteRestricted };
        return Error::new(kind);
    }
    let kind = if error.is_a(Kind::Relationship) {
        ErrorType::RelationshipValueInvalid
    } else if error.is_a(Kind::Structure) {
        ErrorType::DocumentInvalidStructure
    } else if error.is_a(Kind::Limit) {
        if change.is_some() && api == Api::Tables {
            ErrorType::ColumnLimitExceeded
        } else {
            ErrorType::AttributeLimitExceeded
        }
    } else if error.is_a(Kind::Type) {
        if let Some((attribute, value)) = change {
            if value.to_double() <= 0.0 {
                return Error::with_message(ErrorType::GeneralArgumentInvalid, message);
            }
            let label = if api == Api::Tables { "Column" } else { "Attribute" };
            return Error::with_message(
                ErrorType::AttributeTypeInvalid,
                format!("{label} \"{attribute}\" is not a number"),
            );
        }
        ErrorType::AttributeTypeInvalid
    } else if error.is_a(Kind::Transaction) {
        ErrorType::TransactionFailed
    } else if error.is_a(Kind::Query) {
        ErrorType::GeneralQueryInvalid
    } else if error.is_a(Kind::Authorization) {
        return Error::new(ErrorType::UserUnauthorized);
    } else {
        return error.into();
    };
    Error::with_message(kind, message)
}

/// Bulk writes and deletes carry the snapshot captured during replay. Single
/// creates and updates carry the document as the database holds it after commit.
pub(crate) async fn emissions(db: &Database, api: Api, plan: &Plan, replayed: Replayed) -> Vec<Emission> {
    let mut emissions = Vec::with_capacity(replayed.events.len());
    for (index, snapshot) in replayed.events {
        let operation = &plan.operations[index];
        let parents = &plan.collections[operation.collection];
        let document = match snapshot {
            Some(mut document) => {
                if matches!(operation.action, Action::Delete) {
                    document.put("$id", Value::from(operation.document_id.as_str()));
                }
                Some(document)
            }
            // The writer need not be a reader. Only the event lookup is internal.
            // Realtime still selects recipients from the collection and document permissions.
            None => match db
                .authorization()
                .skip(db.get_document(&parents.table, &operation.document_id, Vec::new(), false))
                .await
            {
                Ok(document) if !document.is_empty() => Some(document),
                _ => None,
            },
        };
        let Some(document) = document else { continue };
        let (collection, resource) = match api {
            Api::Collections | Api::Documents | Api::Vectors => ("collections", "documents"),
            Api::Tables => ("tables", "rows"),
        };
        let (group, id) = (api.group_param(), api.resource_param());
        let event =
            format!("databases.[databaseId].{collection}.[{group}].{resource}.[{id}].{}", operation.action.event());
        let document_id =
            if operation.action.bulk() { document.id().to_owned() } else { operation.document_id.clone() };
        emissions.push(emission(api, parents, document, event, document_id));
    }
    emissions
}

/// The event of one document a write of several left.
pub(crate) fn emission(
    api: Api,
    parents: &Parents,
    mut document: Document,
    event: String,
    document_id: String,
) -> Emission {
    document.remove("$collection");
    document.remove("$tenant");
    let mut payload = document.plain_copy();
    payload.set(ArrayKey::normalize(Str::from("$databaseId")), php_std::Value::from(parents.database.id()));
    payload.set(ArrayKey::normalize(Str::from(api.context_attribute())), php_std::Value::from(parents.collection.id()));
    let payload = Bytes::from(
        php_std::json::encode(&php_std::Value::Array(payload), Flags::UNESCAPED_UNICODE, php_std::json::DEFAULT_DEPTH)
            .unwrap_or_else(|_| "[]".to_owned()),
    );
    let collection_id = parents.collection.id().to_owned();
    Emission {
        event,
        params: vec![
            ("databaseId".to_owned(), parents.database.id().to_owned()),
            ("collectionId".to_owned(), collection_id.clone()),
            ("tableId".to_owned(), collection_id),
            ("documentId".to_owned(), document_id.clone()),
            ("rowId".to_owned(), document_id),
        ],
        payload,
        sensitive: Vec::new(),
        database: Some(Box::new(database_context_of(parents, &parents.collection))),
        bucket: None,
    }
}

#[cfg(test)]
#[path = "../../../utopia/database/tests/probe/mod.rs"]
mod probe;

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use utopia_database::database::Hook;
    use utopia_database::event::Domain;
    use utopia_database::{Attribute, Collection, Error};

    use appwrite_core::platform::DatabaseFailure;

    use super::*;

    /// Refuses every purge of a document.
    struct Refused(AtomicUsize);

    #[async_trait::async_trait]
    impl utopia_database::hook::Lifecycle for Refused {
        async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
            if matches!(event, Domain::DocumentPurged { .. }) {
                self.0.fetch_add(1, Ordering::SeqCst);
                return Err(Error::database("refused by the hook"));
            }
            Ok(())
        }
    }

    /// A transaction that ran twice returns what its second run did, also when an error follows its
    /// commit.
    #[utopia_async::test]
    async fn a_repeated_transaction_returns_its_last_result() {
        let adapter = Arc::new(probe::Probe::new("repeated"));
        let cache = utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::Memory::new()));
        let db = Database::new(adapter.clone(), Arc::new(cache));
        db.authorization().disable();
        db.create(None).await.unwrap();
        let attributes = vec![Attribute::integer("run")];
        let runs = Collection::create("runs", "runs", attributes, vec![], None, false, Default::default());
        db.create_collection(runs.unwrap()).await.unwrap();
        let row = |run: i64| Document::from_pairs([("$id", Value::from("r1")), ("run", Value::Int(run))]).unwrap();
        db.create_document("runs", row(0)).await.unwrap();
        let refused = Arc::new(Refused(AtomicUsize::new(0)));
        db.add_hook(Hook::lifecycle(refused.clone())).unwrap();

        let runs = AtomicUsize::new(0);
        let result = with_transaction(&db, || {
            let run = runs.fetch_add(1, Ordering::SeqCst) as i64 + 1;
            let (db, adapter) = (&db, &adapter);
            async move {
                db.update_document("runs", "r1", row(run)).await?;
                if run == 1 {
                    adapter.fail_commits(vec![Error::transaction("the connection was lost")]);
                }
                Ok(run)
            }
        })
        .await;

        assert_eq!(result.unwrap(), 2);
        assert_eq!((runs.into_inner(), refused.0.load(Ordering::SeqCst)), (2, 1));
        let stored = db.get_document("runs", "r1", Vec::new(), false).await.unwrap();
        assert_eq!(stored.get("run"), Some(&Value::Int(2)));

        let refused = |error: Error| {
            let failure = Failure { error: Box::new(error), operation: None, missing_field: false };
            let answer = refusal(Api::Tables, failure);
            (answer.kind.name(), answer.database_failure(), answer.nothing_stored())
        };
        let lost = || {
            Error::transaction("the transaction was lost").with_previous(Error::database("MySQL server has gone away"))
        };
        assert_eq!(refused(lost()), ("general_unknown", Some(DatabaseFailure::Unreachable), true));
        let unknown = Error::unconfirmed("the commit could not be confirmed").with_previous(lost());
        let (_, failure, nothing_stored) = refused(unknown);
        assert_eq!((failure, nothing_stored), (Some(DatabaseFailure::CommitUnconfirmed), false));
        assert_eq!(refused(Error::transaction("rolled back")), ("transaction_failed", None, false));
    }
}
