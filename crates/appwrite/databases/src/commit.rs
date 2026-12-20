//! Committing a transaction's staged operations (the commit of `Transactions\Update::action()`):
//! the operations replayed in order inside one database transaction, as the caller, each with the
//! `$createdAt` it was staged at as the request timestamp, then one event for each document written.
//!
//! Only plain `create`, `update` and `delete` of a collection without relationships, in one
//! database on the project's own server, are replayed here ([`plan`]). Anything else, or any
//! operation whose value is an operator, is left to PHP before the transaction is claimed.

use std::collections::HashSet;
use std::sync::Mutex;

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Create,
    Update,
    Delete,
}

impl Action {
    fn event(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Update => "update",
            Self::Delete => "delete",
        }
    }
}

struct Operation {
    action: Action,
    document_id: String,
    data: Array,
    created_at: DateTime,
    /// The index of the operation's collection in [`Plan::collections`].
    collection: usize,
}

/// The staged operations of a transaction that this port replays.
pub(crate) struct Plan {
    pub database: Document,
    collections: Vec<Parents>,
    operations: Vec<Operation>,
}

impl Plan {
    pub fn len(&self) -> usize {
        self.operations.len()
    }
}

/// `logs` as a plan, `None` when any operation is not one this port replays: an action other than
/// `create`, `update` and `delete`, an operator, an update that sets permissions (PHP purges the
/// collection's cached lists around it), a collection with relationships, or a second database.
pub(crate) async fn plan(db: &Database, logs: &[Document]) -> Result<Option<Plan>> {
    let mut database: Option<(String, Document)> = None;
    let mut collections: Vec<(String, Parents)> = Vec::new();
    let mut operations = Vec::new();

    for log in logs {
        let action = match text(log.get("action")).as_str() {
            "create" => Action::Create,
            "update" => Action::Update,
            "delete" => Action::Delete,
            _ => return Ok(None),
        };
        let data = match log.get("data") {
            Some(value) => match fields(value) {
                Some(data) => data,
                None => return Ok(None),
            },
            None => Array::new(),
        };
        let document_id = text(log.get("documentId"));
        if document_id.is_empty() {
            return Ok(None);
        }
        if action != Action::Delete {
            let json = php_std::Value::Array(data.clone()).to_json();
            if has_operator(&json) || (action == Action::Update && data.get_str("$permissions").is_some()) {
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
pub(crate) struct Failure {
    pub error: Box<utopia_database::Error>,
    pub document_id: Option<String>,
}

/// The operations of `plan`, in one transaction of `db`, as the caller.
pub(crate) async fn replay(db: &Database, plan: &Plan) -> std::result::Result<Replayed, Failure> {
    let current: Mutex<Option<String>> = Mutex::new(None);
    let deleted: Mutex<Vec<Option<Document>>> = Mutex::new(Vec::new());
    let outcome = db
        .with_transaction(|| {
            let (current, deleted) = (&current, &deleted);
            async move {
                let mut touched: HashSet<(usize, String)> = HashSet::new();
                let mut before: Vec<Option<Document>> = Vec::with_capacity(plan.operations.len());
                for operation in &plan.operations {
                    let table = &plan.collections[operation.collection].table;
                    let id = &operation.document_id;
                    *current.lock().unwrap_or_else(|e| e.into_inner()) = Some(id.clone());
                    // A document an earlier operation of the commit wrote is written again now.
                    let key = (operation.collection, id.clone());
                    let dependent = match operation.action {
                        Action::Delete => touched.remove(&key),
                        Action::Create | Action::Update => !touched.insert(key),
                    };
                    let stamp = || Some(operation.created_at.clone());
                    let mut data = operation.data.clone();
                    for key in METADATA {
                        data.remove(&ArrayKey::normalize(Str::from(key)));
                    }
                    let mut removed = None;
                    match operation.action {
                        Action::Create => {
                            data.set(ArrayKey::normalize(Str::from("$id")), Value::from(id.as_str()));
                            db.with_request_timestamp(stamp(), db.create_document(table, Document::new(data)?)).await?;
                        }
                        Action::Update => {
                            let update = db.update_document(table, id, Document::new(data)?);
                            let written = db.with_request_timestamp(if dependent { None } else { stamp() }, update);
                            if written.await?.is_empty() && !dependent {
                                return Err(utopia_database::Error::new(Kind::NotFound, ""));
                            }
                        }
                        Action::Delete => {
                            // Lock the event snapshot until deletion. Only this read is internal.
                            let read = db.get_document(table, id, Vec::new(), true);
                            let stored = db.authorization().skip(read).await?;
                            removed = (!stored.is_empty()).then_some(stored);
                            let delete = db.delete_document(table, id);
                            let done = db.with_request_timestamp(if dependent { None } else { stamp() }, delete);
                            if !done.await? && !dependent {
                                return Err(utopia_database::Error::new(Kind::NotFound, ""));
                            }
                        }
                    }
                    before.push(removed);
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
            document_id: current.into_inner().unwrap_or_else(|e| e.into_inner()),
        }),
    }
}

/// What `Update.php`'s catch blocks answer a failed replay with.
pub(crate) fn refusal(api: Api, failure: Failure) -> Error {
    let Failure { error, document_id } = failure;
    let error = *error;
    let message = error.message().to_owned();
    if error.is_a(Kind::NotFound) {
        return api.not_found(document_id.as_deref().unwrap_or("unknown"));
    }
    if error.is_a(Kind::Duplicate) || error.is_a(Kind::Conflict) {
        return Error::new(ErrorType::TransactionConflict);
    }
    let kind = if error.is_a(Kind::Relationship) {
        ErrorType::RelationshipValueInvalid
    } else if error.is_a(Kind::Structure) {
        ErrorType::DocumentInvalidStructure
    } else if error.is_a(Kind::Limit) {
        ErrorType::AttributeLimitExceeded
    } else if error.is_a(Kind::Type) {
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
