//! Reads within a transaction (`Appwrite\Databases\TransactionState::getDocument()`): a document
//! as the transaction's staged operations leave it, read by the transaction's owner, a key or a
//! privileged user, before the transaction is committed.
//!
//! PHP reads the transaction, its operations and the stored document one after another, without
//! a snapshot across them, and so does this: the same reads, in the same order.
//!
//! Rust serves the staged state only where it rebuilds it exactly as PHP does. Where an
//! operation needs PHP's in-memory query matching (`bulkUpdate`, `bulkDelete`) or a value PHP
//! would add with its own type juggling, [`Staged::Unported`] hands the request to PHP.

use appwrite_core::database::documents::sequence_text;
use appwrite_core::platform::Context;
use appwrite_core::{Error, ErrorType, Result};

use php_std::value::Number;
use utopia_database::value::{Array, Ext, KeyRef, to_text};
use utopia_database::{Database, Document, PermissionType, Query, Value};

/// `isTransactionTypeMismatch()` of either document API: legacy and TablesDB, a missing type
/// being legacy.
const ALLOWED_TYPES: [&str; 2] = ["legacy", "tablesdb"];

/// The state the staged operations leave one document in (`replay()`, one entry of its state).
#[derive(Debug, Clone)]
pub(crate) enum Staged {
    /// No operation of the transaction stages the document: read it as stored.
    None,
    /// The transaction deletes the document: it reads as missing.
    Deleted,
    /// The transaction creates the document with these attributes.
    Created(Document),
    /// The transaction updates (`update`) or upserts (`upsert`) the document: `document` holds the
    /// staged values, laid over the stored ones, and `increments` the changes to add to stored
    /// values the transaction has not staged.
    Changed { upsert: bool, document: Document, increments: Vec<(String, Number)> },
    /// An operation Rust does not replay as PHP does: leave the read to PHP.
    Unported,
}

/// The transaction `transaction_id` as the read finds it (`getTransactionState()` and the
/// endpoint's own check): refused as not found when a key or privileged user names a missing one,
/// or when it is of a type the API does not serve. `None` when it is not pending, or not visible
/// to the caller, so the read sees the stored document alone.
pub(crate) async fn transaction(context: &Context, db: &Database, transaction_id: &str) -> Result<Option<Document>> {
    let trusted = crate::api::trusted(context);
    let read = db.get_document("transactions", transaction_id, Vec::new(), false);
    let transaction = if trusted { db.authorization().skip(read).await? } else { read.await? };
    if (trusted && transaction.is_empty()) || (!transaction.is_empty() && mismatch(&transaction)) {
        return Err(Error::with_params(ErrorType::TransactionNotFound, &[transaction_id]));
    }
    let pending = matches!(transaction.get("status"), Some(Value::Str(status)) if status.as_bytes() == b"pending");
    Ok((!transaction.is_empty() && pending).then_some(transaction))
}

/// `isTransactionTypeMismatch()`: `getAttribute('type') ?: 'legacy'` outside the allowed types.
fn mismatch(transaction: &Document) -> bool {
    match transaction.get("type") {
        Some(kind) if kind.truthy() => match kind {
            Value::Str(kind) => !ALLOWED_TYPES.iter().any(|t| kind.as_bytes() == t.as_bytes()),
            _ => true,
        },
        _ => false,
    }
}

/// The operations staged in `transaction`, in order (`getLogs()`): read without authorization.
pub(crate) async fn logs(db: &Database, transaction: &Document) -> Result<Vec<Document>> {
    let queries = vec![
        Query::equal("transactionInternalId", [sequence_text(transaction)]),
        Query::order_asc("", None),
        Query::limit(i64::MAX),
    ];
    Ok(db.authorization().skip(db.find("transactionLogs", queries, PermissionType::Read)).await?)
}

/// Whether `operations` stage anything in collection `table`: when none do,
/// `TransactionState::listDocuments()` and `countDocuments()` read the stored rows as a plain
/// list does. Any operation on the table counts, even one that stages nothing.
pub(crate) fn touches(operations: &[Document], table: &str) -> bool {
    operations.iter().any(|operation| collection_of(operation) == table)
}

/// `database_<sequence>_collection_<sequence>`, the collection an operation is staged in.
fn collection_of(operation: &Document) -> String {
    format!(
        "database_{}_collection_{}",
        text(operation.get("databaseInternalId")),
        text(operation.get("collectionInternalId")),
    )
}

/// The state `operations` leave document `document_id` of collection `table` in (`replay()`,
/// keeping only that document's entry). `table` is `database_<sequence>_collection_<sequence>`.
pub(crate) fn replay(operations: &[Document], table: &str, document_id: &str) -> Staged {
    let mut state = Staged::None;
    for operation in operations {
        if collection_of(operation) != table {
            continue;
        }
        let action = text(operation.get("action"));
        let named = operation.get("documentId").map(|id| text(Some(id)));
        let data = operation.get("data").cloned().unwrap_or(Value::Null);
        state = match action.as_str() {
            "create" | "upsert" => {
                let Some(fields) = fields(&data) else { return Staged::Unported };
                // `$documentId ?? $data['$id']`: an operation naming an empty ID stages nothing.
                let id = match &named {
                    Some(id) => Some(id.clone()).filter(|id| !id.is_empty() && id != "0"),
                    None => id_of(&fields),
                };
                if id.as_deref() != Some(document_id) {
                    continue;
                }
                let mut document = Document::from_array_unchecked(fields);
                if action == "create" {
                    if !document.has("$id") {
                        document.put("$id", Value::from(document_id));
                    }
                    Staged::Created(document)
                } else {
                    Staged::Changed { upsert: true, document, increments: Vec::new() }
                }
            }
            "update" if named.as_deref() == Some(document_id) => {
                let Some(fields) = fields(&data) else { return Staged::Unported };
                update(state, fields)
            }
            "delete" if named.as_deref() == Some(document_id) => Staged::Deleted,
            "increment" | "decrement" if named.as_deref() == Some(document_id) => {
                let Some(fields) = fields(&data) else { return Staged::Unported };
                match increment(state, &action, &fields) {
                    Some(next) => next,
                    None => return Staged::Unported,
                }
            }
            "bulkCreate" | "bulkUpsert" => {
                let Value::Array(documents) = &data else { return Staged::Unported };
                let mut next = state;
                for item in documents.values() {
                    let Some(fields) = fields(item) else { return Staged::Unported };
                    if id_of(&fields).as_deref() != Some(document_id) {
                        continue;
                    }
                    next = match (action.as_str(), next) {
                        ("bulkCreate", _) => Staged::Created(Document::from_array_unchecked(fields)),
                        (_, staged @ (Staged::Created(_) | Staged::Changed { .. })) => assign(staged, fields, true),
                        // PHP's `isset()` finds a deleted entry and fails setting its missing
                        // document: PHP alone handles it.
                        (_, Staged::Deleted | Staged::Unported) => return Staged::Unported,
                        _ => Staged::Changed {
                            upsert: true,
                            document: Document::from_array_unchecked(fields),
                            increments: Vec::new(),
                        },
                    };
                }
                next
            }
            // In-memory query matching over the staged documents: PHP's alone for now.
            "bulkUpdate" | "bulkDelete" => return Staged::Unported,
            _ => state,
        };
    }
    state
}

/// An `update` of the document: its values laid over the staged ones, cancelling increments of
/// the same attributes, or a new `update` entry.
fn update(state: Staged, fields: Array) -> Staged {
    match state {
        staged @ (Staged::Created(_) | Staged::Changed { .. }) => assign(staged, fields, false),
        // `$state[...][$id]` exists with `exists => false` after a delete: PHP's `isset()` is true
        // for it, and `setAttribute()` on its missing `document` throws. PHP alone handles it.
        Staged::Deleted | Staged::Unported => Staged::Unported,
        Staged::None => {
            Staged::Changed { upsert: false, document: Document::from_array_unchecked(fields), increments: Vec::new() }
        }
    }
}

/// `fields` set on a staged entry, `$id` skipped unless `with_id` (`bulkUpsert` sets it too), each
/// cancelling a pending increment of the same attribute. The action stays what it was.
fn assign(staged: Staged, fields: Array, with_id: bool) -> Staged {
    let set = |document: &mut Document, increments: Option<&mut Vec<(String, Number)>>| {
        let mut increments = increments;
        for (key, value) in fields.iter() {
            let key = key_text(key);
            if key == "$id" && !with_id {
                continue;
            }
            if let Some(increments) = increments.as_deref_mut() {
                increments.retain(|(attribute, _)| *attribute != key);
            }
            document.put(key, value.clone());
        }
    };
    match staged {
        Staged::Created(mut document) => {
            set(&mut document, None);
            Staged::Created(document)
        }
        Staged::Changed { upsert, mut document, mut increments } => {
            set(&mut document, Some(&mut increments));
            Staged::Changed { upsert, document, increments }
        }
        other => other,
    }
}

/// An `increment` or `decrement`: added to the staged value when the transaction creates the
/// document or stages the attribute, else kept as a change to the stored value. `None` where PHP
/// would add a value that is not a plain number.
fn increment(state: Staged, action: &str, fields: &Array) -> Option<Staged> {
    let attribute = attribute_of(fields);
    // `if ($attribute === '' || !$entry['exists']) break;`: the state stays as it was.
    if attribute.is_empty() {
        return Some(state);
    }
    let (mut entry, created) = match state {
        Staged::Created(document) => (Staged::Created(document), true),
        Staged::Changed { .. } => (state, false),
        Staged::None => (Staged::Changed { upsert: false, document: Document::empty(), increments: Vec::new() }, false),
        Staged::Deleted => return Some(Staged::Deleted),
        Staged::Unported => return None,
    };
    let value = match fields.get_str("value") {
        None | Some(Value::Null) => Number::Int(1),
        Some(value) => number(value)?,
    };
    let delta = if action == "increment" { value } else { negate(value) };
    match &mut entry {
        Staged::Created(document) | Staged::Changed { document, .. } if created || document.has(&attribute) => {
            let current = match document.get(&attribute) {
                None => Number::Int(0),
                Some(current) => number(current)?,
            };
            document.put(attribute, number_value(add_numbers(current, delta)));
        }
        Staged::Changed { increments, .. } => match increments.iter_mut().find(|(key, _)| *key == attribute) {
            Some((_, total)) => *total = add_numbers(*total, delta),
            None => increments.push((attribute, delta)),
        },
        _ => {}
    }
    Some(entry)
}

/// What a read within a transaction returns.
#[derive(Debug)]
pub(crate) enum Read {
    /// The document as the transaction sees it.
    Found(Document),
    /// The document reads as missing.
    Missing,
    /// The overlay needs PHP's arithmetic on a stored value that is not a plain number.
    Unported,
}

/// The document a read returns from `stored` (the stored document, empty when missing) and the
/// staged state (`getDocument()` without queries).
pub(crate) fn overlay(stored: Document, staged: Staged) -> Read {
    let found = |document: Option<Document>| document.map_or(Read::Unported, Read::Found);
    match staged {
        Staged::None | Staged::Unported if stored.is_empty() => Read::Missing,
        Staged::None | Staged::Unported => Read::Found(stored),
        Staged::Deleted => Read::Missing,
        Staged::Created(document) => Read::Found(document),
        Staged::Changed { document, increments, .. } if !stored.is_empty() => {
            found(merge(stored, &document, &increments))
        }
        Staged::Changed { upsert: true, document, increments } => found(add(document, &increments)),
        Staged::Changed { .. } => Read::Missing,
    }
}

/// `merge()`: the staged values (`getAttributes()`, so not the internal ones) laid over the stored
/// document, then the pending increments added.
fn merge(mut stored: Document, staged: &Document, increments: &[(String, Number)]) -> Option<Document> {
    for (key, value) in staged.attributes().iter() {
        stored.put(key_text(key), value.clone());
    }
    add(stored, increments)
}

/// `increment()`: each pending change added to the value the document holds (`?? 0`); `None`
/// when that value is not a plain number.
fn add(mut document: Document, increments: &[(String, Number)]) -> Option<Document> {
    for (attribute, delta) in increments {
        let current = match document.get(attribute) {
            None => Number::Int(0),
            Some(value) => number(value)?,
        };
        document.put(attribute.clone(), number_value(add_numbers(current, *delta)));
    }
    Some(document)
}

/// Whether the overlay needs the stored document (`getDocument()` reads it for an update or
/// upsert, and when nothing is staged).
pub(crate) fn needs_stored(staged: &Staged) -> bool {
    matches!(staged, Staged::None | Staged::Unported | Staged::Changed { .. })
}

/// `attributeOf()`: `attribute`, or `column` as TablesDB stages it.
fn attribute_of(fields: &Array) -> String {
    fields.get_str("attribute").or_else(|| fields.get_str("column")).map(|v| text(Some(v))).unwrap_or_default()
}

/// A plain integer or float. PHP would also add numeric strings, booleans and nulls with its own
/// juggling; Rust leaves those to PHP.
fn number(value: &Value) -> Option<Number> {
    match value {
        Value::Int(n) => Some(Number::Int(*n)),
        Value::Float(f) => Some(Number::Float(*f)),
        _ => None,
    }
}

/// `$a + $b`: integers that overflow become floats.
fn add_numbers(a: Number, b: Number) -> Number {
    match (a, b) {
        (Number::Int(x), Number::Int(y)) => x.checked_add(y).map_or(Number::Float(x as f64 + y as f64), Number::Int),
        _ => Number::Float(as_f64(a) + as_f64(b)),
    }
}

fn as_f64(n: Number) -> f64 {
    match n {
        Number::Int(n) => n as f64,
        Number::Float(f) => f,
    }
}

/// An array key as PHP reads it as a string.
fn key_text(key: KeyRef<'_>) -> String {
    match key {
        KeyRef::Int(n) => n.to_string(),
        KeyRef::Str(bytes) => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// `-$value`.
fn negate(n: Number) -> Number {
    match n {
        Number::Int(n) => n.checked_neg().map_or(Number::Float(-(n as f64)), Number::Int),
        Number::Float(f) => Number::Float(-f),
    }
}

fn number_value(n: Number) -> Value {
    match n {
        Number::Int(n) => Value::Int(n),
        Number::Float(f) => Value::Float(f),
    }
}

/// An operation's `data`: the attributes of a document, as an array or a decoded document.
fn fields(data: &Value) -> Option<Array> {
    match data {
        Value::Array(fields) | Value::Object(fields) => Some(fields.clone()),
        Value::Ext(Ext::Document(document)) => Some(document.as_array().clone()),
        _ => None,
    }
}

fn id_of(fields: &Array) -> Option<String> {
    fields.get_str("$id").filter(|id| id.truthy()).map(|id| text(Some(id)))
}

/// A scalar as PHP's string interpolation reads it.
fn text(value: Option<&Value>) -> String {
    value.map(to_text).unwrap_or_default()
}
