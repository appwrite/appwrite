//! Staging a write in a transaction instead of making it (`Http/Databases/Action.php`'s `stage()`
//! and what each write checks before it): the document as the transaction leaves it, the
//! transaction's own state, the caller's right to the write, then one `transactionLogs` row per
//! operation, which the commit replays.
//!
//! A write of a collection with relationships is left to PHP, as is any the transaction's
//! operations do not replay for here ([`Staged::Unported`]). Every refusal comes before the
//! first write, so PHP serves the request whole.

use php_std::datetime::{DateTime, TzInfo};
use utopia_database::database::BATCH_SIZE;
use utopia_database::value::{ArrayKey, KeyRef, Str};
use utopia_database::{Array, Database, Document, Kind, Value};

use appwrite_core::database::documents::sequence_text;
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};

use crate::Api;
use crate::api::{self, Parents};
use crate::transaction::{self, Read, Staged};
use crate::unported::Unported;

/// `APP_LIMIT_DATABASE_TRANSACTION`: the operations of one transaction, unless the plan sets
/// `databasesTransactionSize`.
const MAX_OPERATIONS: i64 = 100;

/// The transaction `id` as the caller may read it, empty when there is none: a key or privileged
/// user reads any.
pub(crate) async fn transaction(context: &impl api::Caller, db: &Database, id: &str) -> Result<Document> {
    let read = db.get_document("transactions", id, Vec::new(), false);
    Ok(if api::trusted(context) { db.authorization().skip(read).await? } else { read.await? })
}

/// `getAttribute('status', '') === 'pending'`.
pub(crate) fn pending(transaction: &Document) -> bool {
    matches!(transaction.get("status"), Some(Value::Str(status)) if status.as_bytes() == b"pending")
}

/// `new \DateTime() > new \DateTime($transaction->getAttribute('expiresAt', 'now'))`.
pub(crate) fn expired(transaction: &Document) -> Result<bool> {
    let Some(Value::Str(expires)) = transaction.get("expiresAt") else { return Ok(false) };
    let parse = |text: &[u8]| {
        DateTime::new(text, None, &TzInfo::utc())
            .map_err(|_| Error::with_message(ErrorType::GeneralUnknown, "Invalid transaction expiry"))
    };
    Ok(parse(b"now")? > parse(expires.as_bytes())?)
}

fn operations(transaction: &Document) -> i64 {
    match transaction.get("operations") {
        Some(Value::Int(n)) => *n,
        _ => 0,
    }
}

fn limit_exceeded(existing: i64, adding: usize, max: i64) -> Error {
    Error::with_message(
        ErrorType::TransactionLimitExceeded,
        format!("Transaction already has {existing} operations, adding {adding} would exceed the maximum of {max}"),
    )
}

/// The checks of `transaction`, read as `id`, before `adding` operations are staged in it; the
/// most operations it may hold. `settled` answers one that is not pending.
pub(crate) fn check(
    context: &impl api::Caller,
    api: Api,
    transaction: &Document,
    id: &str,
    adding: usize,
    settled: impl FnOnce() -> Error,
) -> Result<i64> {
    if transaction.is_empty() || transaction::mismatch(api, transaction) {
        return Err(Error::with_params(ErrorType::TransactionNotFound, &[id]));
    }
    if !pending(transaction) {
        return Err(settled());
    }
    if expired(transaction)? {
        return Err(Error::new(ErrorType::TransactionExpired));
    }
    room(context, transaction, adding)
}

/// [`check`] for one bulk operation, whose actions answer a transaction they can't use as a bad request.
pub(crate) fn check_bulk(context: &impl api::Caller, api: Api, transaction: &Document, id: &str) -> Result<i64> {
    if !transaction.is_empty() && transaction::mismatch(api, transaction) {
        return Err(Error::with_params(ErrorType::TransactionNotFound, &[id]));
    }
    if transaction.is_empty() || !pending(transaction) {
        return Err(Error::with_message(ErrorType::GeneralBadRequest, "Invalid or non\u{2011}pending transaction"));
    }
    room(context, transaction, 1)
}

/// The most operations `transaction` may hold, refused when `adding` would pass it.
fn room(context: &impl api::Caller, transaction: &Document, adding: usize) -> Result<i64> {
    let max = context.transaction_limit().unwrap_or(MAX_OPERATIONS);
    if operations(transaction) + adding as i64 > max {
        return Err(limit_exceeded(operations(transaction), adding, max));
    }
    Ok(max)
}

/// `TransactionState::getDocument()` without queries: the document `id` as `known`, the
/// operations staged so far, leave it, read with the caller's permissions; empty when missing.
pub(crate) async fn staged_document(
    context: &mut ActionContext<'_>,
    databases_db: &Database,
    known: &[Document],
    table: &str,
    id: &str,
) -> Result<Document> {
    let staged = transaction::replay(known, table, id);
    if matches!(staged, Staged::Unported) {
        return Err(context.refuse(Unported::Transaction));
    }
    let stored = if transaction::needs_stored(&staged) {
        databases_db.get_document(table, id, Vec::new(), false).await?
    } else {
        Document::empty()
    };
    match transaction::overlay(stored, staged) {
        Read::Found(document) => Ok(document),
        Read::Missing => Ok(Document::empty()),
        Read::Unported => Err(context.refuse(Unported::Transaction)),
    }
}

/// `TransactionState::stagedView()`: the document `id` as `known`, the operations staged so far,
/// leave it, read without the caller's permissions; `None` when they leave it as stored. Only for
/// the caller's right to update it, never for an answer.
pub(crate) async fn staged_view(
    context: &mut ActionContext<'_>,
    databases_db: &Database,
    known: &[Document],
    parents: &Parents,
    (api, collection_id): (Api, &str),
    id: &str,
) -> Result<Option<Document>> {
    let table = &parents.table;
    let staged = transaction::replay(known, table, id);
    let stored = match staged {
        Staged::None => return Ok(None),
        Staged::Unported => return Err(context.refuse(Unported::Transaction)),
        Staged::Created(_) | Staged::Deleted => Document::empty(),
        Staged::Changed { .. } => {
            let read = databases_db.get_document(table, id, Vec::new(), false);
            databases_db.authorization().skip(read).await.map_err(|error| refused(error, api, collection_id))?
        }
    };
    match transaction::overlay(stored, staged) {
        Read::Found(document) => Ok(Some(document)),
        Read::Missing => Ok(Some(Document::empty())),
        Read::Unported => Err(context.refuse(Unported::Transaction)),
    }
}

/// The operations staged in `transaction`, none when it is missing or not pending
/// (`getTransactionState()`).
pub(crate) async fn known(db: &Database, transaction: &Document) -> Result<Vec<Document>> {
    if transaction.is_empty() || !pending(transaction) {
        return Ok(Vec::new());
    }
    transaction::logs(db, transaction).await
}

/// `authorizeStagedWrite()`: what a refused staged write of collection `collection_id` answers.
pub(crate) fn refused(error: utopia_database::Error, api: Api, collection_id: &str) -> Error {
    let message = error.message().to_owned();
    if error.is_a(Kind::Authorization) {
        Error::with_message(ErrorType::UserUnauthorized, message)
    } else if error.is_a(Kind::NotFound) {
        api.parent_not_found(collection_id)
    } else if error.is_a(Kind::Relationship) {
        Error::with_message(ErrorType::RelationshipValueInvalid, message)
    } else if error.is_a(Kind::Structure) {
        Error::with_message(ErrorType::GeneralBadRequest, message)
    } else {
        error.into()
    }
}

/// The `transactionLogs` row of one operation.
pub(crate) fn log(
    parents: &Parents,
    transaction: &Document,
    document_id: Option<&str>,
    action: &str,
    data: Array,
) -> Document {
    let mut log = Document::default();
    log.put("$id", Value::from(appwrite_core::database::unique_id().as_str()));
    log.put("databaseInternalId", Value::from(parents.database_sequence().as_str()));
    log.put("collectionInternalId", Value::from(sequence_text(&parents.collection).as_str()));
    log.put("transactionInternalId", Value::from(sequence_text(transaction).as_str()));
    log.put("documentId", document_id.map_or(Value::Null, Value::from));
    log.put("action", Value::from(action));
    log.put("data", Value::Array(data));
    log
}

/// Single writes return their own document, so they need no transaction readback.
pub(crate) async fn stage(
    context: &impl api::Caller,
    db: &Database,
    id: &str,
    parents: &Parents,
    log: Document,
    max: i64,
) -> Result<()> {
    let logs = transaction::seal(vec![log], [parents])?;
    stage_inner(context, db, id, logs, max, false).await.map(|_| ())
}

/// The operations endpoint returns the transaction itself. `parents` are the collections of `logs`.
pub(crate) async fn stage_operations(
    context: &impl api::Caller,
    db: &Database,
    id: &str,
    parents: impl IntoIterator<Item = &Parents>,
    logs: Vec<Document>,
    max: i64,
) -> Result<Document> {
    let logs = transaction::seal(logs, parents)?;
    stage_inner(context, db, id, logs, max, true).await
}

/// `stage()`: `logs` added to the transaction `id`, whose state is checked again under a lock on
/// it, so concurrent staging cannot pass the limit and a commit cannot claim the transaction
/// between the checks and the write.
async fn stage_inner(
    context: &impl api::Caller,
    db: &Database,
    id: &str,
    logs: Vec<Document>,
    max: i64,
    read_back: bool,
) -> Result<Document> {
    let adding = logs.len();
    let (current, staged) = db
        .with_transaction(|| {
            let logs = logs.clone();
            async move {
                let current = db.get_document("transactions", id, Vec::new(), true).await?;
                // Returned, not failed: `with_transaction()` runs again after errors it does not know.
                let open = pending(&current) && matches!(expired(&current), Ok(false));
                if !open || operations(&current) + adding as i64 > max {
                    return Ok((current, None));
                }
                db.create_documents("transactionLogs", logs, BATCH_SIZE, None).await?;
                let staged = db
                    .increase_document_attribute("transactions", id, "operations", Value::Int(adding as i64), None)
                    .await?;
                // The increment returns the old $updatedAt. Read the stored response under the same lock.
                let staged =
                    if read_back { db.get_document("transactions", id, Vec::new(), true).await? } else { staged };
                Ok((current, Some(staged)))
            }
        })
        .await?;
    // The increment purges the cache before COMMIT, so a concurrent read can cache the old count
    // again. A shadow cannot purge, and wrote nothing. The operations are staged, so a failure is
    // logged, not answered.
    if !context.shadow()
        && let Err(error) = db.purge_cached_document("transactions", id).await
    {
        tracing::warn!(error = %error, "Failed to purge a transaction after staging its operations");
    }
    if !pending(&current) {
        return Err(Error::new(ErrorType::TransactionNotReady));
    }
    match staged {
        Some(staged) => Ok(staged),
        None if expired(&current)? => Err(Error::new(ErrorType::TransactionExpired)),
        None => Err(limit_exceeded(operations(&current), adding, max)),
    }
}

/// The document a staged write answers with: its `$id`, `$collectionId` (`$tableId`) and
/// `$databaseId`, then each of `parts` spread over them.
pub(crate) fn answer(api: Api, id: &str, collection_id: &str, database_id: &str, parts: &[&Array]) -> Document {
    let mut document = Document::default();
    document.put("$id", Value::from(id));
    document.put(api.context_attribute(), Value::from(collection_id));
    document.put("$databaseId", Value::from(database_id));
    for part in parts {
        for (key, value) in part.iter() {
            match key {
                // `[...$array]` numbers integer keys again.
                KeyRef::Int(_) => {
                    let _ = document.as_array_mut().push(value.clone());
                }
                KeyRef::Str(key) => {
                    document.as_array_mut().set(ArrayKey::normalize(Str::from(key)), value.clone());
                }
            }
        }
    }
    document
}
