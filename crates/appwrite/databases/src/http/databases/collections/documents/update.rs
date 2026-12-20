//! `PATCH /v1/databases/:databaseId/collections/:collectionId/documents/:documentId`:
//! `Modules/Databases/Http/Databases/Collections/Documents/Update.php`, which TablesDB's
//! `updateRow` extends ([`update`]).

use std::sync::Arc;

use serde_json::Value as Json;
use utopia_database::database::Hook;
use utopia_database::value::list;
use utopia_database::{Database, Document, Permission, Role, Value};
use utopia_http::Response;
use utopia_validators::object::Nullable;
use utopia_validators::object::json::Object;

use appwrite_core::platform::{Context, Route};
use appwrite_core::unported::refuse;
use appwrite_core::{Error, Result};

use crate::api;
use crate::metadata::{Graph, Metadata};
use crate::staging;
use crate::unported::Unported;
use crate::write::{self, Catalog, Refusals, WRITE_LIMITS};
use crate::{Api, DOCUMENTS_WRITE, model};

pub const ROUTE: Route = route!(
    PATCH "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId",
    namespace: "databases",
    name: "updateDocument",
    sdk: "updateDocument",
    scopes: DOCUMENTS_WRITE,
    event: Some("databases.[databaseId].collections.[collectionId].documents.[documentId].update"),
    audit: ("document.update", "database/{request.databaseId}/collection/{request.collectionId}/document/{response.$id}"),
    abuse: WRITE_LIMITS,
    check_relationships: Api::Collections,
    usage: "database/{request.databaseId}/collection/{request.collectionId}/document/{response.$id}",
    action: action
);

/// `PATCH /v1/databases/:databaseId/collections/:collectionId/documents/:documentId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    update(context, Api::Collections).await
}

/// `Documents\Update::action()`: the document `documentId` (`rowId`) updated with `data` and,
/// when given, `permissions`; staged in `transactionId` when one is named.
pub(crate) async fn update(context: &mut Context, api: Api) -> Result<Response> {
    save(context, api, Operation::Update).await
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operation {
    Update,
    Upsert,
}

pub(crate) async fn save(context: &mut Context, api: Api, operation: Operation) -> Result<Response> {
    write::transaction_param(context)?;
    let db = context.db()?;
    let uid = api::uid(&db);
    let database_id = context.required_str("databaseId", &uid)?;
    let collection_id = context.required_str(api.group_param(), &uid)?;
    let document_id = match (operation, api) {
        (Operation::Upsert, Api::Collections) => {
            context.required_str(api.resource_param(), &write::CustomId(db.max_uid_length()))?
        }
        _ => context.required_str(api.resource_param(), &uid)?,
    };
    let data = context.optional("data", Json::Array(Vec::new()), &Object::default())?;
    let permissions = context.optional("permissions", Json::Null, &Nullable(write::PermissionsParam::new()))?;
    let transaction_id = context.optional("transactionId", Json::Null, &Nullable(uid))?;
    let timestamp = write::request_timestamp(context)?;

    let mut data = write::data(&data);
    let permissions: Option<Vec<String>> = match &permissions {
        Json::Array(items) => Some(items.iter().filter_map(Json::as_str).map(str::to_owned).collect()),
        _ => None,
    };
    if data.is_empty() && permissions.is_none() {
        return Err(Error::new(match api {
            Api::Collections => appwrite_core::ErrorType::DocumentMissingPayload,
            Api::Tables => appwrite_core::ErrorType::RowMissingPayload,
        }));
    }

    let parents = write::parents(context, api, &db, &database_id, &collection_id).await?;
    if !transaction_id.is_null() && (operation == Operation::Upsert || parents.has_relationships()) {
        return Err(refuse(context, Unported::Transaction));
    }
    let relationship_keys = write::sensitive(&parents.collection);
    if transaction_id.is_null() {
        write::parse_operators(&mut data, &relationship_keys)?;
    }

    let databases_db = write::write_database(context, &parents.database).await?;
    let graph = Graph::load(&db, &parents, true).await?;
    let metadata = Arc::new(Metadata::new(&database_id, api.context_attribute(), graph));
    databases_db.add_hook(Hook::decorator(metadata))?;

    if operation == Operation::Upsert && databases_db.adapter().upserts().is_none() {
        return Err(refuse(context, Unported::UpsertAdapter));
    }

    // Only PATCH requires an existing document. PUT reads it only to inherit permissions.
    let caller_provided = permissions.is_some();
    let mut transaction = Document::empty();
    let document = if let Json::String(transaction_id) = &transaction_id {
        transaction = staging::transaction(context, &db, transaction_id).await?;
        let known = staging::known(&db, &transaction).await?;
        staging::document(context, &databases_db, &known, &parents.table, &document_id).await?
    } else if operation == Operation::Update || !caller_provided {
        let read = databases_db.get_document(&parents.table, &document_id, Vec::new(), false);
        databases_db.authorization().skip(databases_db.skip_relationships(read)).await?
    } else {
        Document::default()
    };
    if operation == Operation::Update && document.is_empty() {
        return Err(api.not_found(&document_id));
    }
    // An existing document whose permissions were not sent keeps the ones its locked row holds.
    let permissions = match write::permissions(context, permissions)? {
        Some(permissions) => Some(permissions),
        None if document.is_empty() => Some(
            context
                .roles_user()
                .filter(|user| !user.id.is_empty() && user.id != "0")
                .map(|user| {
                    let role = Role::user(&user.id, "");
                    vec![Permission::read(&role), Permission::update(&role), Permission::delete(&role)]
                })
                .unwrap_or_default(),
        ),
        None => None,
    };

    let privileged = api::trusted(context);
    data.set(key("$id"), Value::from(document_id.as_str()));
    data.remove(&key("$permissions"));
    if let Some(permissions) = &permissions {
        data.set(key("$permissions"), list(permissions.iter().map(|p| Value::from(p.as_str()))));
    }
    let mut catalog = Catalog::new(&db, &parents);
    write::prepare(api, &mut data, parents.collection.clone(), &mut catalog, privileged).await?;
    write::remove_readonly(api, &mut data, privileged);
    let new_document = Document::new(data.clone())?;

    let writes = write::writes(&parents.collection, &[&data], &mut catalog).await?;
    let database_sequence = parents.database_sequence();
    context.resource_metric(write::METRIC_WRITES, writes.max(1), "database", parents.database.id(), &database_sequence);

    if let Json::String(transaction_id) = &transaction_id {
        let not_ready = || Error::new(appwrite_core::ErrorType::TransactionNotReady);
        let max = staging::check(context, &transaction, transaction_id, 1, not_ready)?;
        if !privileged {
            databases_db
                .authorize_update(&parents.table, &document, &new_document, None)
                .await
                .map_err(|error| staging::refused(error, api, &collection_id))?;
        }
        let log = staging::log(&parents, &transaction, Some(&document_id), "update", data.clone());
        staging::stage(context, &db, transaction_id, vec![log], max).await?;
        let parts = [&document.array_copy(), &data];
        let answer = staging::answer(api, &document_id, &collection_id, &database_id, &parts);
        // `$queueForEvents->reset()`.
        context.events.event = Some(String::new());
        return model::document(context, api, answer);
    }

    write::validate_timestamps(api, &data, &databases_db)?;

    let purge = caller_provided && parents.collection.get("documentSecurity").is_some_and(Value::truthy);
    let lists = if purge { Some(write::list_cache(&db, &parents.database, &collection_id).await) } else { None };
    if let Some(lists) = &lists {
        write::purge_before(lists).await?;
    }
    let mutation = async {
        match operation {
            Operation::Update => {
                databases_db
                    .with_request_timestamp(
                        timestamp,
                        databases_db.with_preserve_dates(
                            true,
                            databases_db.update_document(&parents.table, document.id(), new_document),
                        ),
                    )
                    .await
            }
            Operation::Upsert => {
                let write_one = || upsert(&databases_db, &parents.table, new_document.clone());
                databases_db
                    .with_preserve_dates(true, async {
                        if parents.has_relationships() {
                            databases_db.with_transaction(write_one).await
                        } else {
                            write_one().await
                        }
                    })
                    .await
            }
        }
    };
    // Keep the nested relationship transaction off the stack through the receipt scopes.
    let mutation = Box::pin(mutation);
    let (updated, readback) = match operation {
        Operation::Update => {
            let commit = crate::readback::Commit::default();
            let slot = crate::readback::sample(context);
            let write = crate::receipt::record_with_commit(
                context,
                &parents,
                &databases_db,
                mutation,
                |doc| Some(doc),
                None,
                commit.observer(context, slot.is_ok()),
            );
            let (result, snapshot) = if slot.is_ok() {
                let capture = utopia_database::database::readback::capture_update(write);
                crate::readback::with_nested(context, &parents.table, capture).await
            } else {
                (write.await, None)
            };
            (result, Some((commit, slot, snapshot)))
        }
        Operation::Upsert => {
            // The upsert writes the whole document, so it reads back as a create does.
            let commit = crate::readback::Commit::default();
            let slot = crate::readback::sample(context);
            let write = crate::receipt::record_with_commit(
                context,
                &parents,
                &databases_db,
                mutation,
                |doc| Some(doc),
                None,
                commit.observer(context, slot.is_ok()),
            );
            let (result, snapshot) = if slot.is_ok() {
                utopia_database::database::readback::capture(write).await
            } else {
                (write.await, None)
            };
            (result, Some((commit, slot, snapshot)))
        }
    };
    if let Some(lists) = &lists {
        write::purge_after(lists).await;
    }
    let updated = match updated {
        Ok(updated) => updated,
        Err(error) => {
            let refusals = Refusals {
                api,
                db: &db,
                parents: &parents,
                collection_id: &collection_id,
                document_id: &document_id,
                any_authorization_message: false,
            };
            return Err(refusals.answer(error).await);
        }
    };

    let updated = if operation == Operation::Upsert && updated.is_empty() {
        databases_db.get_document(&parents.table, &document_id, Vec::new(), false).await?
    } else {
        updated
    };
    let updated_id = updated.id().to_owned();
    let (mut response, payload) = model::written(context, api, updated)?;
    if let Some((commit, slot, snapshot)) = readback {
        commit.schedule(&mut response, slot, snapshot.filter(|row| row.is_target(&parents.table, &updated_id)));
    }
    context.events.payload = Some(payload);
    context.events.sensitive = relationship_keys;
    write::event(context, &parents, &database_id, &updated_id);
    Ok(response)
}

fn key(name: &str) -> php_std::types::ArrayKey {
    php_std::types::ArrayKey::normalize(utopia_database::value::Str::from(name))
}

/// Match PHP's batch event even for a single PUT. An unchanged document has no callback.
async fn upsert(db: &Database, table: &str, document: Document) -> utopia_database::Result<Document> {
    let mut written = Document::default();
    let mut collect = |(document, _): (Document, Option<Document>)| {
        written = document;
        Ok(())
    };
    db.upsert_documents(table, vec![document], utopia_database::database::BATCH_SIZE, Some(&mut collect), None).await?;
    Ok(written)
}
