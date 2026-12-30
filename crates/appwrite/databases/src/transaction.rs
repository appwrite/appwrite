//! Reads within a transaction (`Appwrite\Databases\TransactionState::getDocument()`): a document
//! as the transaction's staged operations leave it, read by the transaction's owner, a key or a
//! privileged user, before the transaction is committed.
//!
//! PHP reads the transaction, its operations and the stored document one after another, without
//! a snapshot across them, and so does this: the same reads, in the same order.
//!
//! Rust serves the staged state only where it rebuilds it exactly as PHP does. Where an
//! operation needs an unsupported filter or a value PHP
//! would add with its own type juggling, [`Staged::Unported`] hands the request to PHP.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use appwrite_core::database::documents::sequence_text;
use appwrite_core::{Error, ErrorType, Result};

use php_std::value::Number;
use utopia_database::value::{Array, ArrayKey, Ext, KeyRef, Str, to_text};
use utopia_database::{Database, Document, PermissionType, Query, Value};
use utopia_query::{Method, OrderDirection, Value as QValue};

use crate::Api;
use crate::api::Parents;

pub(crate) mod model;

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
pub(crate) async fn transaction(
    context: &impl crate::api::Caller,
    api: Api,
    db: &Database,
    transaction_id: &str,
) -> Result<Option<Document>> {
    let trusted = crate::api::trusted(context);
    let transaction = crate::staging::transaction(context, db, transaction_id).await?;
    if (trusted && transaction.is_empty()) || (!transaction.is_empty() && mismatch(api, &transaction)) {
        return Err(Error::with_params(ErrorType::TransactionNotFound, &[transaction_id]));
    }
    let pending = matches!(transaction.get("status"), Some(Value::Str(status)) if status.as_bytes() == b"pending");
    Ok((!transaction.is_empty() && pending).then_some(transaction))
}

/// `isTransactionTypeMismatch()`: `getAttribute('type') ?: 'legacy'` outside the allowed types.
pub(crate) fn mismatch(api: Api, transaction: &Document) -> bool {
    match transaction.get("type") {
        Some(kind) if kind.truthy() => !api.serves(transaction),
        _ => !api.allowed_types().contains(&"legacy"),
    }
}

/// The operations staged in `transaction`, in order (`getLogs()`): read without authorization.
pub(crate) async fn logs(db: &Database, transaction: &Document) -> Result<Vec<Document>> {
    let queries = vec![
        Query::equal("transactionInternalId", [sequence_text(transaction)]),
        Query::order_asc("", None),
        Query::limit(i64::MAX),
    ];
    let mut logs = db.authorization().skip(db.find("transactionLogs", queries, PermissionType::Read)).await?;
    for log in &mut logs {
        if let Some(data) = open(log) {
            log.put("data", data);
        }
    }
    Ok(logs)
}

/// `StagedData::KEY`: what sealed data is stored under, which no attribute can be named.
const SEALED: &str = "$sealed";

/// `StagedData::seal()`: `logs` with the data of those staged in a collection of `parents` that has
/// an encrypted attribute stored sealed. One with a relationship may hold related rows that do.
pub(crate) fn seal<'a>(
    mut logs: Vec<Document>,
    parents: impl IntoIterator<Item = &'a Parents>,
) -> Result<Vec<Document>> {
    let secret: Vec<Value> = parents
        .into_iter()
        .filter(|parents| parents.has_relationships() || parents.has_encrypted())
        .map(|parents| Value::from(sequence_text(&parents.collection).as_str()))
        .collect();
    for log in &mut logs {
        if !log.get("collectionInternalId").is_some_and(|collection| secret.contains(collection)) {
            continue;
        }
        let Some(data @ Value::Array(fields)) = log.get("data") else { continue };
        if fields.is_empty() {
            continue;
        }
        let mut value = Array::new();
        value.set(
            ArrayKey::normalize(Str::from("transaction")),
            log.get("transactionInternalId").cloned().unwrap_or(Value::Null),
        );
        value.set(ArrayKey::normalize(Str::from("data")), data.clone());
        let refuse = |message: String| Error::with_message(ErrorType::GeneralUnknown, message);
        let plain = php_std::json::encode(&Value::Array(value), Default::default(), php_std::json::DEFAULT_DEPTH)
            .map_err(|_| refuse("Staged data cannot be encoded".to_owned()))?;
        let mut sealed = Array::new();
        let stored = appwrite_core::crypto::encrypt_env(plain.as_bytes()).map_err(refuse)?;
        sealed.set(ArrayKey::normalize(Str::from(SEALED)), Value::from(stored.as_str()));
        log.put("data", Value::Array(sealed));
    }
    Ok(logs)
}

/// `StagedData::open()`: the data of an operation stored sealed for its own transaction, else `None`.
fn open(log: &Document) -> Option<Value> {
    let Some(Value::Array(fields)) = log.get("data") else { return None };
    let Some(Value::Str(sealed)) = fields.get_str(SEALED).filter(|_| fields.len() == 1) else { return None };
    let plain = appwrite_core::crypto::decrypt_env(std::str::from_utf8(sealed.as_bytes()).ok()?)?;
    let opened = php_std::json::decode(&plain, Some(true), php_std::json::DEFAULT_DEPTH, Default::default()).ok()?;
    let Value::Array(opened) = utopia_database::value::from_plain(opened) else { return None };
    let (Some(Value::Str(of)), Some(Value::Str(transaction))) =
        (opened.get_str("transaction"), log.get("transactionInternalId"))
    else {
        return None;
    };
    if transaction.as_bytes().is_empty() || of.as_bytes() != transaction.as_bytes() {
        return None;
    }
    let Some(Value::Array(data)) = opened.get_str("data") else { return None };
    // As the `json` filter gives data that is not sealed: what has an `$id`, and such items, are documents.
    if data.get_str("$id").is_some() {
        return Document::from_storage(data.clone()).ok().map(Value::from);
    }
    let mut decoded = Array::with_capacity(data.len());
    for (key, item) in data.clone() {
        let item = match item {
            Value::Array(row) if row.get_str("$id").is_some() => Value::from(Document::from_storage(row).ok()?),
            other => other,
        };
        decoded.set(key, item);
    }
    Some(Value::Array(decoded))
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
        state = match step(state, operation, document_id) {
            Some(next) => next,
            None => return Staged::Unported,
        };
    }
    state
}

/// The state `operations` leave every document of collection `table` in (`replay()`'s
/// `$state[$collectionId]`), in the order PHP's array holds them: by the first operation that
/// stages each. A document no operation stages has no entry. `None` where [`replay()`] would be
/// [`Staged::Unported`] for any document of the table.
pub(crate) fn replay_table(operations: &[Document], table: &str) -> Option<Vec<(String, Staged)>> {
    let mut entries: Vec<(String, Staged)> = Vec::new();
    let mut positions: HashMap<String, usize> = HashMap::new();
    for operation in operations {
        if collection_of(operation) != table {
            continue;
        }
        let action = text(operation.get("action"));
        if matches!(action.as_str(), "bulkUpdate" | "bulkDelete") {
            let change = BulkChange::parse(&action, operation.get("data")?)?;
            for (_, entry) in &mut entries {
                *entry = change.apply(std::mem::replace(entry, Staged::None))?;
            }
            continue;
        }
        // A state PHP fails to reach (an update after a delete) fails its whole read.
        let mut apply = |id: String, next: &mut dyn FnMut(Staged) -> Option<Staged>| -> Option<()> {
            let reached = |staged: Staged| Some(staged).filter(|staged| !matches!(staged, Staged::Unported));
            match positions.get(&id) {
                Some(&position) => {
                    let entry = &mut entries[position].1;
                    *entry = reached(next(std::mem::replace(entry, Staged::None))?)?;
                }
                None => {
                    let staged = reached(next(Staged::None)?)?;
                    if !matches!(staged, Staged::None) {
                        positions.insert(id.clone(), entries.len());
                        entries.push((id, staged));
                    }
                }
            }
            Some(())
        };
        let named = operation.get("documentId").map(|id| text(Some(id)));
        let data = operation.get("data").cloned().unwrap_or(Value::Null);
        // The document each operation stages, as `step()` names it: any other is left as it is.
        let id = match action.as_str() {
            "create" | "upsert" => staged_id(named, &fields(&data)?),
            "update" | "delete" | "increment" | "decrement" => named,
            "bulkCreate" | "bulkUpsert" => {
                let Value::Array(documents) = &data else { return None };
                for item in documents.values() {
                    let fields = fields(item)?;
                    if let Some(id) = id_of(&fields) {
                        apply(id, &mut |state| bulk_item(&action, state, fields.clone()))?;
                    }
                }
                continue;
            }
            _ => continue,
        };
        if let Some(id) = id {
            let document_id = id.clone();
            apply(id, &mut |state| step(state, operation, &document_id))?;
        }
    }
    Some(entries)
}

/// One operation of the collection applied to the state of document `document_id` (`replay()`'s
/// `switch`, for that document): `None` where Rust does not replay it as PHP does.
fn step(state: Staged, operation: &Document, document_id: &str) -> Option<Staged> {
    let action = text(operation.get("action"));
    let named = operation.get("documentId").map(|id| text(Some(id)));
    let data = operation.get("data").cloned().unwrap_or(Value::Null);
    Some(match action.as_str() {
        "create" | "upsert" => {
            let fields = fields(&data)?;
            if staged_id(named, &fields).as_deref() != Some(document_id) {
                return Some(state);
            }
            if action == "upsert" {
                return upsert(state, fields, document_id);
            }
            let mut document = Document::from_array_unchecked(fields);
            if !document.has("$id") {
                document.put("$id", Value::from(document_id));
            }
            Staged::Created(document)
        }
        "update" if named.as_deref() == Some(document_id) => update(state, fields(&data)?),
        "delete" if named.as_deref() == Some(document_id) => Staged::Deleted,
        "increment" | "decrement" if named.as_deref() == Some(document_id) => {
            increment(state, &action, &fields(&data)?)?
        }
        "bulkCreate" | "bulkUpsert" => {
            let Value::Array(documents) = &data else { return None };
            let mut next = state;
            for item in documents.values() {
                let fields = fields(item)?;
                if id_of(&fields).as_deref() != Some(document_id) {
                    continue;
                }
                next = bulk_item(&action, next, fields)?;
            }
            next
        }
        "bulkUpdate" | "bulkDelete" => BulkChange::parse(&action, &data)?.apply(state)?,
        _ => state,
    })
}

/// PHP filters only documents already in the log, before merging them with stored rows.
/// Parse once per operation for list reads. Other query shapes still need PHP.
struct BulkChange {
    filters: Vec<Filter>,
    patch: Option<Array>,
}

impl BulkChange {
    fn parse(action: &str, data: &Value) -> Option<Self> {
        let data = fields(data)?;
        let Value::Array(queries) = data.get_str("queries")? else { return None };
        // An empty filter list matches every live entry staged so far.
        let mut filters = Vec::new();
        for raw in queries.values() {
            let Value::Str(raw) = raw else { return None };
            let query = Query::parse_bytes(raw.as_bytes(), false).ok()?;
            let attribute = query.attribute();
            if attribute.is_empty() || attribute.contains('.') || !scalar_filter(&query) {
                return None;
            }
            if attribute.starts_with('$') && !id_filter(&query) {
                return None;
            }
            if !matches!(query.method(), Method::IsNull | Method::IsNotNull) && query.values().is_empty() {
                return None;
            }
            filters.push(Filter::from(&query));
        }
        let patch = if action == "bulkUpdate" { Some(fields(data.get_str("data")?)?) } else { None };
        Some(Self { filters, patch })
    }

    fn apply(&self, state: Staged) -> Option<Staged> {
        let document = match &state {
            Staged::Created(document) | Staged::Changed { document, .. } => document,
            _ => return Some(state),
        };
        if !matches(document, &self.filters)? {
            return Some(state);
        }
        Some(match &self.patch {
            Some(patch) => assign(state, patch),
            None => Staged::Deleted,
        })
    }
}

/// The document a `create` or `upsert` stages: `$documentId ?? $data['$id']`, an operation
/// naming an empty ID staging nothing.
fn staged_id(named: Option<String>, fields: &Array) -> Option<String> {
    match named {
        Some(id) => Some(id).filter(|id| !id.is_empty() && id != "0"),
        None => id_of(fields),
    }
}

/// One document of a `bulkCreate` or `bulkUpsert` applied to its state.
fn bulk_item(action: &str, state: Staged, fields: Array) -> Option<Staged> {
    if action == "bulkCreate" {
        return Some(Staged::Created(Document::from_array_unchecked(fields)));
    }
    let id = id_of(&fields)?;
    upsert(state, fields, &id)
}

/// An `upsert` or one document of a `bulkUpsert` (`upsert()`): laid over the staged document, or
/// a new document, created when the transaction deleted the stored one so its values are not
/// merged back in.
fn upsert(mut state: Staged, fields: Array, document_id: &str) -> Option<Staged> {
    // An earlier update may have staged only a patch. PHP sets the operation's ID
    // on every upsert so later bulk filters can match it before the stored row is read.
    match &mut state {
        Staged::Created(document) | Staged::Changed { document, .. } => {
            document.put("$id", Value::from(document_id));
            Some(assign(state, &fields))
        }
        Staged::Deleted | Staged::None => {
            let mut document = Document::from_array_unchecked(fields);
            document.put("$id", Value::from(document_id));
            // Staged without any, a new document reads with none, as it would once stored.
            if document.get("$permissions").is_none_or(|value| matches!(value, Value::Null)) {
                document.put("$permissions", Value::Array(Array::new()));
            }
            Some(if matches!(state, Staged::Deleted) {
                Staged::Created(document)
            } else {
                Staged::Changed { upsert: true, document, increments: Vec::new() }
            })
        }
        Staged::Unported => None,
    }
}

/// An `update` of the document: its values laid over the staged ones, cancelling increments of
/// the same attributes, or a new `update` entry.
fn update(state: Staged, fields: Array) -> Staged {
    match state {
        staged @ (Staged::Created(_) | Staged::Changed { .. }) => assign(staged, &fields),
        // `$state[...][$id]` exists with `exists => false` after a delete: PHP's `isset()` is true
        // for it, and `setAttribute()` on its missing `document` throws. PHP alone handles it.
        Staged::Deleted | Staged::Unported => Staged::Unported,
        Staged::None => {
            Staged::Changed { upsert: false, document: Document::from_array_unchecked(fields), increments: Vec::new() }
        }
    }
}

/// Preserve the staged ID and action. Each assignment cancels a pending increment of that field.
fn assign(staged: Staged, fields: &Array) -> Staged {
    let set = |document: &mut Document, increments: Option<&mut Vec<(String, Number)>>| {
        let mut increments = increments;
        for (key, value) in fields.iter() {
            let key = key_text(key);
            if key == "$id" {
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
        Some(value) => counter_amount(value)?,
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

/// PHP adds numeric strings as numbers when building the staged view. Keep the
/// original operand in the log for the database's integer and decimal handling.
pub(crate) fn counter_amount(value: &Value) -> Option<Number> {
    match value {
        Value::Str(s) => {
            let (amount, _) = php_std::value::numeric_bytes_ex(s.as_bytes())?;
            as_f64(amount).is_finite().then_some(amount)
        }
        _ => number(value),
    }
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
pub(crate) fn fields(data: &Value) -> Option<Array> {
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
pub(crate) fn text(value: Option<&Value>) -> String {
    value.map(to_text).unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------
// Lists over staged rows: `TransactionState::listPlainDocuments()`, `resolveStaged()` and
// `countDocuments()`, for the queries [`listable()`] accepts.
// ---------------------------------------------------------------------------------------------

/// `TransactionState::DEFAULT_LIMIT`.
pub(crate) const DEFAULT_LIMIT: i64 = 25;

/// The attribute types whose values a staged row holds as PHP's in-memory matching and ordering
/// read them: plain scalars, never converted by the database's `convertQueries()` (a datetime
/// filter value is, and the staged values are not).
const SCALAR_TYPES: [&str; 8] = ["string", "varchar", "text", "mediumtext", "longtext", "integer", "double", "boolean"];

/// The internal attributes a list over staged rows orders by: `sortKey()` gives a staged create
/// without a timestamp the pending treatment, and ranks it by its place in the transaction.
const ORDER_INTERNALS: [&str; 4] = ["", "$sequence", "$createdAt", "$updatedAt"];

/// Internal IDs are absent from schema attributes. Keep the validator's value counts.
fn id_filter(query: &Query) -> bool {
    if query.attribute() != "$id" {
        return false;
    }
    let values = query.values();
    let valid_count = match query.method() {
        Method::Equal => !values.is_empty(),
        Method::NotEqual => values.len() == 1,
        _ => false,
    };
    valid_count && values.values().all(|value| matches!(value, QValue::Str(_)))
}

/// Whether a list over staged rows with `queries` is served here: only limits, offsets, orders
/// (`orderAsc`, `orderDesc`) by a scalar attribute of `collection` or by `$createdAt`,
/// `$updatedAt` or `$sequence`, and the filters [`matches()`] evaluates as
/// `documentMatchesFilters()` does, on scalar attributes with scalar values. No select, cursor,
/// random order, `distinct`, join or aggregation.
pub(crate) fn listable(queries: &[Query], collection: &Document) -> bool {
    let attributes = collection.documents("attributes").unwrap_or_default();
    let scalar = |key: &str| {
        attributes.iter().any(|attribute| {
            matches!(attribute.get("key"), Some(Value::Str(k)) if k.as_bytes() == key.as_bytes())
                && matches!(attribute.get("type"), Some(Value::Str(t)) if SCALAR_TYPES.iter().any(|s| t.as_bytes() == s.as_bytes()))
                && !attribute.get("array").is_some_and(Value::truthy)
        })
    };
    queries.iter().all(|query| match query.method() {
        Method::Limit | Method::Offset => true,
        Method::OrderAsc | Method::OrderDesc => {
            ORDER_INTERNALS.contains(&query.attribute()) || scalar(query.attribute())
        }
        _ => id_filter(query) || (scalar_filter(query) && scalar(query.attribute())),
    })
}

/// Filters shared by list reads and bulk replay. The staged field itself is checked
/// by `matches()` because operations can precede schema validation.
fn scalar_filter(query: &Query) -> bool {
    match query.method() {
        Method::Between | Method::NotBetween if query.values().len() != 2 => false,
        Method::Between
        | Method::NotBetween
        | Method::Equal
        | Method::NotEqual
        | Method::LessThan
        | Method::LessThanEqual
        | Method::GreaterThan
        | Method::GreaterThanEqual
        | Method::IsNull
        | Method::IsNotNull => query.values().values().all(|value| {
            matches!(value, QValue::Null | QValue::Bool(_) | QValue::Int(_) | QValue::Float(_) | QValue::Str(_))
        }),
        _ => false,
    }
}

/// A staged document as a plain read sees it (`resolveStaged()`): the document, whether it
/// matches the filters, and its place among the rows not stored yet (`$pending`).
#[derive(Debug)]
pub(crate) struct Resolved {
    pub document: Document,
    pub matches: bool,
    pub pending: Option<usize>,
}

/// `resolveStaged()` over `staged` ([`replay_table()`]), with `stored` the stored rows of the
/// staged IDs the caller can read and `stored_matches` the IDs of those the database finds
/// `filters` match. A staged update of a row the caller cannot read is dropped, a staged create
/// or an upsert of a row that is not stored is pending, and anything else is laid over its stored
/// row. Whether a row matches is decided by [`matches()`] for a pending row or one whose staged
/// changes touch a filtered attribute, and by the database otherwise. `None` where PHP would add
/// to a value that is not a plain number, or a filter compares values [`matches()`] does not.
pub(crate) fn resolve(
    staged: &[(String, Staged)],
    stored: &HashMap<String, Document>,
    stored_matches: &HashSet<String>,
    filters: &[Query],
) -> Option<Vec<Resolved>> {
    let filters: Vec<Filter> = filters.iter().map(Filter::from).collect();
    let mut resolved = Vec::new();
    let mut pending = 0;
    for (id, state) in staged {
        let row = stored.get(id);
        let (document, changes, increments) = match state {
            Staged::Deleted => continue,
            Staged::None | Staged::Unported => return None,
            Staged::Created(changes) => (pend(changes.clone(), &[], id)?, changes, &[][..]),
            Staged::Changed { upsert, document: changes, increments } => match row {
                Some(row) => (merge(row.clone(), changes, increments)?, changes, &increments[..]),
                None if *upsert => (pend(changes.clone(), increments, id)?, changes, &increments[..]),
                None => continue,
            },
        };
        let is_pending = matches!(state, Staged::Created(_)) || row.is_none();
        let touched = changes
            .attributes()
            .iter()
            .map(|(key, _)| key_text(key))
            .chain(increments.iter().map(|(attribute, _)| attribute.clone()))
            .any(|attribute| filters.iter().any(|filter| filter.attribute == attribute));
        let matched = if is_pending || touched { matches(&document, &filters)? } else { stored_matches.contains(id) };
        let place = is_pending.then(|| {
            pending += 1;
            pending - 1
        });
        resolved.push(Resolved { document, matches: matched, pending: place });
    }
    Some(resolved)
}

/// A row not stored yet: its staged values, increments added, under its ID.
fn pend(document: Document, increments: &[(String, Number)], id: &str) -> Option<Document> {
    let mut document = add(document, increments)?;
    document.put("$id", Value::from(id));
    Some(document)
}

/// Convert query operands to database values once per filter, before walking staged rows.
struct Filter {
    attribute: String,
    method: Method,
    values: Array,
}

impl From<&Query> for Filter {
    fn from(query: &Query) -> Self {
        Self {
            attribute: query.attribute().to_owned(),
            method: query.method(),
            values: utopia_database::value::from_query_array(query.values()),
        }
    }
}

/// `documentMatchesFilters()` for the filters [`listable()`] accepts, with PHP's loose
/// comparisons (`in_array()`, `<`, `>`); `None` for a value that is not a scalar.
fn matches(document: &Document, filters: &[Filter]) -> Option<bool> {
    for filter in filters {
        let value = document.get(&filter.attribute).unwrap_or(&Value::Null);
        if !scalar(value) {
            return None;
        }
        let values = &filter.values;
        // `$values[0]`, `null` when missing.
        let first = values.get(&ArrayKey::Int(0)).unwrap_or(&Value::Null);
        let null = matches!(value, Value::Null);
        let matched = match filter.method {
            Method::Equal => php_std::sort::in_array(value, values, false),
            Method::NotEqual => !php_std::sort::in_array(value, values, false),
            // `$docValue < $values[0]`, `$docValue <= $values[0]`.
            Method::LessThan => !null && value.compare(first) < 0,
            Method::LessThanEqual => !null && value.compare(first) <= 0,
            // `$docValue > $values[0]` is `$values[0] < $docValue` to PHP.
            Method::GreaterThan => !null && first.compare(value) < 0,
            Method::GreaterThanEqual => !null && first.compare(value) <= 0,
            Method::Between | Method::NotBetween => {
                // Both predicates reject missing fields. PHP includes both endpoints.
                let last = values.get(&ArrayKey::Int(1))?;
                let inside = first.compare(value) <= 0 && value.compare(last) <= 0;
                !null && inside == (filter.method == Method::Between)
            }
            Method::IsNull => null,
            Method::IsNotNull => !null,
            _ => return None,
        };
        if !matched {
            return Some(false);
        }
    }
    Some(true)
}

fn scalar(value: &Value) -> bool {
    matches!(value, Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Str(_))
}

/// The order a read returns rows in (`orders()`), from the queries' order attributes and
/// directions, with the `$sequence` tie break the database adds: in the leading order's
/// direction when that is by `$createdAt` or `$updatedAt`, else ascending.
pub(crate) fn orders(attributes: &[String], directions: &[OrderDirection]) -> Vec<(String, OrderDirection)> {
    let mut orders: Vec<(String, OrderDirection)> = attributes
        .iter()
        .zip(directions)
        .filter(|(_, direction)| **direction != OrderDirection::Random)
        .map(|(attribute, direction)| {
            (if attribute.is_empty() { "$sequence".to_owned() } else { attribute.clone() }, *direction)
        })
        .collect();
    if !orders.iter().any(|(attribute, _)| attribute == "$id" || attribute == "$sequence") {
        let direction = match orders.first() {
            Some((attribute, direction)) if attribute == "$createdAt" || attribute == "$updatedAt" => *direction,
            _ => OrderDirection::Asc,
        };
        orders.push(("$sequence".to_owned(), direction));
    }
    orders
}

/// One order's place of a row (`sortKey()`'s `[int, mixed, int]`): a null value first, then the
/// values, then the rows not stored yet in the order the transaction stages them.
#[derive(Debug, Clone)]
pub(crate) enum Key {
    Null,
    Value(Value),
    Pending(usize),
}

/// `sortKey()`: the place of `document` in each of `orders`, `pending` its place among the rows
/// not stored yet. Such a row sorts after every stored one on `$sequence`, and on a `$createdAt`
/// or `$updatedAt` it has no value for.
pub(crate) fn sort_key(document: &Document, orders: &[(String, OrderDirection)], pending: Option<usize>) -> Vec<Key> {
    orders
        .iter()
        .map(|(attribute, _)| {
            let sequence = attribute == "$sequence";
            let value = if sequence { None } else { document.get(attribute) };
            match pending {
                Some(place)
                    if sequence || (value.is_none() && (attribute == "$createdAt" || attribute == "$updatedAt")) =>
                {
                    Key::Pending(place)
                }
                // `(int) $document->getSequence()`.
                _ if sequence => Key::Value(Value::Int(text(document.sequence()).parse().unwrap_or(0))),
                _ => value.map_or(Key::Null, |value| Key::Value(value.clone())),
            }
        })
        .collect()
}

/// Whether PHP's `usort()` over `keys` with `compareKeys()` orders them as a stable sort by
/// [`compare_keys()`] does: the values of each order are all numbers, all booleans or all strings,
/// and at most one of those strings may be numeric, so `<=>` is a total order over them (PHP
/// compares two numeric strings as numbers and any other pair byte by byte, which is not).
pub(crate) fn sortable(keys: &[&[Key]], orders: usize) -> bool {
    (0..orders).all(|position| {
        let values = keys.iter().filter_map(|key| match key.get(position) {
            Some(Key::Value(value)) => Some(value),
            _ => None,
        });
        let (mut numbers, mut booleans, mut strings, mut numeric) = (false, false, false, 0);
        for value in values {
            match value {
                Value::Int(_) | Value::Float(_) => numbers = true,
                Value::Bool(_) => booleans = true,
                Value::Str(text) => {
                    strings = true;
                    numeric += usize::from(maybe_numeric(text.as_bytes()));
                }
                _ => return false,
            }
        }
        usize::from(numbers) + usize::from(booleans) + usize::from(strings) <= 1 && numeric <= 1
    })
}

/// Whether `text` may be a PHP numeric string: past PHP's whitespace, only digits, signs, dots
/// and exponents. Every numeric string is; some others are too, and are refused as well.
fn maybe_numeric(text: &[u8]) -> bool {
    let blank = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\x0b' | b'\x0c');
    let start = text.iter().position(|b| !blank(b)).unwrap_or(text.len());
    let end = text.iter().rposition(|b| !blank(b)).map_or(start, |end| end + 1);
    let trimmed = &text[start..end.max(start)];
    !trimmed.is_empty() && trimmed.iter().all(|b| matches!(b, b'0'..=b'9' | b'+' | b'-' | b'.' | b'e' | b'E'))
}

/// `compareKeys()`: the first order the rows differ on decides, reversed when descending.
pub(crate) fn compare_keys(a: &[Key], b: &[Key], orders: &[(String, OrderDirection)]) -> Ordering {
    for ((x, y), (_, direction)) in a.iter().zip(b).zip(orders) {
        // `[int, mixed, int] <=> [int, mixed, int]`, element by element.
        let ordering = match (x, y) {
            (Key::Null, Key::Null) => Ordering::Equal,
            (Key::Value(x), Key::Value(y)) => x.compare(y).cmp(&0),
            (Key::Pending(x), Key::Pending(y)) => x.cmp(y),
            _ => tag(x).cmp(&tag(y)),
        };
        if ordering != Ordering::Equal {
            return if *direction == OrderDirection::Desc { ordering.reverse() } else { ordering };
        }
    }
    Ordering::Equal
}

fn tag(key: &Key) -> u8 {
    match key {
        Key::Null => 0,
        Key::Value(_) => 1,
        Key::Pending(_) => 2,
    }
}
