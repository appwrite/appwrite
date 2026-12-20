//! Committing a transaction's staged operations (the commit of `Transactions\Update::action()`):
//! replay single writes in order as the caller, in one database transaction. A document's
//! first mutation uses its staging timestamp. Later writes see the prior result. A delete
//! clears that state. Unsupported plans are left to PHP before the transaction is claimed.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use bytes::Bytes;
use php_std::datetime::{DateTime, TzInfo};
use php_std::json::Flags;
use utopia_database::value::{ArrayKey, Str};
use utopia_database::{Array, Database, Document, Kind, PermissionType, Query, Value};

use appwrite_core::database::documents::sequence_text;
use appwrite_core::platform::Emission;
use appwrite_core::{Error, ErrorType, Result};

use crate::Api;
use crate::api::Parents;
use crate::transaction::{fields, text};
use crate::write::{database_context_of, has_operator};

/// What `stripResponseMetadata()` removes from a staged document.
const METADATA: [&str; 4] = ["$databaseId", "$collectionId", "$tableId", "$sequence"];

enum Action {
    Create,
    Update,
    Upsert,
    Change { increase: bool, attribute: String, value: Value, bound: Option<Value> },
    Delete,
}

impl Action {
    fn event(&self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Update | Self::Upsert | Self::Change { .. } => "update",
            Self::Delete => "delete",
        }
    }
}

/// Staging and commit can use different APIs. Prefer the committing API's field
/// name and accept the other spelling, as TransactionState::attributeOf does.
fn change(api: Api, data: &Array, increase: bool) -> Option<Action> {
    let (primary, fallback) = match api {
        Api::Collections => ("attribute", "column"),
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
    /// A dependent upsert overlays the previous write result, preserving its id.
    /// Strip response metadata after merging so it cannot re-enter the write.
    fn document(&self, prior: Option<Document>) -> utopia_database::Result<Document> {
        let mut data = self.data.clone();
        let id = ArrayKey::normalize(Str::from("$id"));
        if let Some(mut previous) = prior {
            data.remove(&id);
            previous.set_many(data)?;
            data = previous.into_array();
        } else if matches!(self.action, Action::Create | Action::Upsert) {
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
        self.operations.iter().any(|op| matches!(op.action, Action::Upsert))
    }

    pub fn len(&self) -> usize {
        self.operations.len()
    }
}

/// Decline unsupported operations before the claim, including permission changes
/// requiring list-cache purges, operators, relationships and multiple databases.
pub(crate) async fn plan(db: &Database, api: Api, logs: &[Document]) -> Result<Option<Plan>> {
    let mut database: Option<(String, Document)> = None;
    let mut collections: Vec<(String, Parents)> = Vec::new();
    let mut operations = Vec::new();

    for log in logs {
        let data = match log.get("data") {
            Some(value) => match fields(value) {
                Some(data) => data,
                None => return Ok(None),
            },
            None => Array::new(),
        };
        let name = text(log.get("action"));
        let action = match name.as_str() {
            "create" => Action::Create,
            "update" => Action::Update,
            "upsert" => Action::Upsert,
            "increment" | "decrement" => {
                let Some(change) = change(api, &data, name == "increment") else { return Ok(None) };
                change
            }
            "delete" => Action::Delete,
            _ => return Ok(None),
        };
        let document_id = text(log.get("documentId"));
        if document_id.is_empty() {
            return Ok(None);
        }
        if !matches!(action, Action::Delete) {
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

/// The document of `collection` whose `$sequence` is `sequence`, read without authorization.
async fn find(db: &Database, collection: &str, sequence: &str) -> Result<Document> {
    let queries = vec![Query::equal("$sequence", [sequence.to_owned()]), Query::limit(1)];
    let found = db.authorization().skip(db.find(collection, queries, PermissionType::Read)).await?;
    Ok(found.into_iter().next().unwrap_or_default())
}

/// The documents the deletes removed, by operation: what their events carry.
pub(crate) struct Replayed {
    deleted: Vec<Option<Document>>,
}

/// A replay that failed: the error, and the document it was working on.
pub(crate) struct Failure<'a> {
    error: Box<utopia_database::Error>,
    operation: Option<&'a Operation>,
    missing_field: bool,
}

/// The operations of the plan, in one transaction as the caller.
pub(crate) async fn replay<'a>(db: &Database, plan: &'a Plan) -> std::result::Result<Replayed, Failure<'a>> {
    let current = AtomicUsize::new(usize::MAX);
    let missing_field = AtomicBool::new(false);
    let keep_documents = plan.needs_upserts();
    let deleted: Mutex<Vec<Option<Document>>> = Mutex::new(Vec::new());
    let outcome = db
        .with_transaction(|| {
            let (current, deleted, missing_field) = (&current, &deleted, &missing_field);
            async move {
                // Rebuild state on every retry. Only upserts need the previous document.
                current.store(usize::MAX, Ordering::Relaxed);
                missing_field.store(false, Ordering::Relaxed);
                let mut state: HashMap<(usize, &str), Document> = HashMap::new();
                let mut before = Vec::with_capacity(plan.operations.len());
                for (index, operation) in plan.operations.iter().enumerate() {
                    current.store(index, Ordering::Relaxed);
                    let table = &plan.collections[operation.collection].table;
                    let id = operation.document_id.as_str();
                    let key = (operation.collection, id);
                    let prior = state.remove(&key);
                    let dependent = prior.is_some();
                    let stamp = (!dependent || matches!(operation.action, Action::Create))
                        .then(|| operation.created_at.clone());
                    let written = match &operation.action {
                        Action::Create => {
                            let create = db.create_document(table, operation.document(None)?);
                            db.with_request_timestamp(stamp, create).await?
                        }
                        Action::Update => {
                            let update = db.update_document(table, id, operation.document(None)?);
                            let document = db.with_request_timestamp(stamp, update).await?;
                            if document.is_empty() && !dependent {
                                return Err(utopia_database::Error::new(Kind::NotFound, ""));
                            }
                            document
                        }
                        Action::Upsert => {
                            let upsert = db.upsert_document(table, operation.document(prior)?);
                            db.with_request_timestamp(stamp, upsert).await?
                        }
                        Action::Change { increase, attribute, value, bound } => {
                            let change = async {
                                if *increase {
                                    db.increase_document_attribute(table, id, attribute, value.clone(), bound.clone())
                                        .await
                                } else {
                                    db.decrease_document_attribute(table, id, attribute, value.clone(), bound.clone())
                                        .await
                                }
                            };
                            let result = db.with_request_timestamp(stamp, change).await;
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
                            before.push((!stored.is_empty()).then_some(stored));
                            continue;
                        }
                    };
                    state.insert(key, if keep_documents { written } else { Document::empty() });
                    before.push(None);
                }
                *deleted.lock().unwrap_or_else(|e| e.into_inner()) = before;
                Ok(())
            }
        })
        .await;
    match outcome {
        Ok(()) => Ok(Replayed { deleted: deleted.into_inner().unwrap_or_else(|e| e.into_inner()) }),
        Err(error) => Err(Failure {
            error: Box::new(error),
            operation: plan.operations.get(current.into_inner()),
            missing_field: missing_field.into_inner(),
        }),
    }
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

/// The write metric of each database the plan wrote to: `(database, operations)`.
pub(crate) fn usage(plan: &Plan) -> (Document, i64) {
    (plan.database.clone(), plan.len() as i64)
}

/// The events of the commit, one per document written, in operation order: a created or updated
/// document as the database holds it now, a deleted one as it was.
pub(crate) async fn emissions(db: &Database, api: Api, plan: &Plan, replayed: Replayed) -> Vec<Emission> {
    let mut emissions = Vec::new();
    for (index, operation) in plan.operations.iter().enumerate() {
        let parents = &plan.collections[operation.collection];
        let document = match operation.action {
            Action::Delete => replayed.deleted.get(index).cloned().flatten().map(|mut gone| {
                gone.put("$id", Value::from(operation.document_id.as_str()));
                gone
            }),
            // The writer need not be a reader. Only the event lookup is internal.
            // Realtime still selects recipients from the collection and document permissions.
            _ => match db
                .authorization()
                .skip(db.get_document(&parents.table, &operation.document_id, Vec::new(), false))
                .await
            {
                Ok(document) if !document.is_empty() => Some(document),
                _ => None,
            },
        };
        let Some(mut document) = document else { continue };
        document.remove("$collection");
        document.remove("$tenant");
        let mut payload = document.plain_copy();
        payload.set(ArrayKey::normalize(Str::from("$databaseId")), php_std::Value::from(parents.database.id()));
        payload.set(
            ArrayKey::normalize(Str::from(api.context_attribute())),
            php_std::Value::from(parents.collection.id()),
        );
        let payload = Bytes::from(
            php_std::json::encode(
                &php_std::Value::Array(payload),
                Flags::UNESCAPED_UNICODE,
                php_std::json::DEFAULT_DEPTH,
            )
            .unwrap_or_else(|_| "[]".to_owned()),
        );
        let (collection, resource) = match api {
            Api::Collections => ("collections", "documents"),
            Api::Tables => ("tables", "rows"),
        };
        let (group, id) = match api {
            Api::Collections => ("collectionId", "documentId"),
            Api::Tables => ("tableId", "rowId"),
        };
        let collection_id = parents.collection.id().to_owned();
        let document_id = operation.document_id.clone();
        emissions.push(Emission {
            event: format!(
                "databases.[databaseId].{collection}.[{group}].{resource}.[{id}].{}",
                operation.action.event()
            ),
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
        });
    }
    emissions
}
