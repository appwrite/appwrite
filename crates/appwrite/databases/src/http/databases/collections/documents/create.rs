//! `POST /v1/databases/:databaseId/collections/:collectionId/documents`:
//! `Modules/Databases/Http/Databases/Collections/Documents/Create.php`, which TablesDB's
//! `createRow` extends ([`create`]). A write of one document (`data`); several at once
//! (`documents`, `rows`) are refused as not ported yet.

use std::sync::Arc;

use http::StatusCode;
use serde_json::Value as Json;
use utopia_database::database::{BATCH_SIZE, Hook};
use utopia_database::value::list;
use utopia_database::{Document, Value};
use utopia_http::Response;
use utopia_validators::object::Nullable;
use utopia_validators::object::json::Object;

use appwrite_core::platform::{Context, Route};
use appwrite_core::unported::refuse;
use appwrite_core::{Error, ErrorType, Result};

use crate::api;
use crate::metadata::{Graph, Metadata};
use crate::staging;
use crate::unported::Unported;
use crate::write::{self, Catalog, Refusals, WRITE_LIMITS};
use crate::{Api, DOCUMENTS_WRITE, model};

pub const ROUTE: Route = route!(
    POST "/v1/databases/:databaseId/collections/:collectionId/documents",
    namespace: "databases",
    name: "createDocument",
    sdk: "createDocument",
    scopes: DOCUMENTS_WRITE,
    event: None,
    audit: ("document.create", "database/{request.databaseId}/collection/{request.collectionId}"),
    abuse: WRITE_LIMITS,
    check_relationships: Api::Collections,
    usage: "database/{request.databaseId}/collection/{request.collectionId}",
    action: action
);

/// The event the action sets.
const EVENT: &str = "databases.[databaseId].collections.[collectionId].documents.[documentId].create";

/// `POST /v1/databases/:databaseId/collections/:collectionId/documents`.
pub async fn action(context: &mut Context) -> Result<Response> {
    create(context, Api::Collections).await
}

/// `Documents\Create::action()` for one document: `data` created as `documentId` (`rowId`), with
/// `permissions`, or all of them for the caller when none are given; staged in `transactionId`
/// when one is named.
pub(crate) async fn create(context: &mut Context, api: Api) -> Result<Response> {
    write::transaction_param(context)?;
    let db = context.db()?;
    let uid = api::uid(&db);
    let database_id = context.required_str("databaseId", &uid)?;
    let document_id =
        context.optional_str(api.resource_param(), "", &write::CustomId(db.max_uid_length()))?.unwrap_or_default();
    let collection_id = context.required_str(api.group_param(), &uid)?;
    let data = context.optional("data", Json::Array(Vec::new()), &Object::default())?;
    let permissions = context.optional("permissions", Json::Null, &Nullable(write::PermissionsParam::new()))?;
    // `documents` (`rows`): a bulk create, which PHP validates and serves.
    if context.param(api.sdk_group()).is_some_and(php_std::value::truthy) {
        return Err(refuse(context, Unported::Bulk));
    }
    let transaction_id = context.optional("transactionId", Json::Null, &Nullable(uid))?;

    let mut data = write::data(&data);
    let permissions: Option<Vec<String>> = match &permissions {
        Json::Array(items) => Some(items.iter().filter_map(Json::as_str).map(str::to_owned).collect()),
        _ => None,
    };
    let (missing, noun) = match api {
        Api::Collections => (ErrorType::DocumentMissingData, "Document"),
        Api::Tables => (ErrorType::RowMissingData, "Row"),
    };
    if data.is_empty() {
        return Err(Error::new(missing));
    }
    if document_id.is_empty() {
        return Err(Error::with_message(
            missing,
            format!("{noun} ID is required when creating a single {}.", noun.to_lowercase()),
        ));
    }

    let parents = write::parents(context, api, &db, &database_id, &collection_id).await?;
    // A key can stage scalar fields without consulting the transaction's
    // related rows. Leave nested ID generation and staged authorization to PHP.
    if !transaction_id.is_null()
        && parents.has_relationships()
        && (!context.is_key()
            || write::relationships(&parents.collection).iter().any(|(name, _)| data.contains_key(&key(name))))
    {
        return Err(refuse(context, Unported::Transaction));
    }
    let databases_db = write::write_database(context, &parents.database).await?;
    let graph = Graph::load(&db, &parents, true).await?;
    let metadata = Arc::new(Metadata::new(&database_id, api.context_attribute(), graph));
    databases_db.add_hook(Hook::decorator(metadata))?;

    let privileged = api::trusted(context);
    data.set(key("$collection"), Value::from(parents.collection.id()));
    let id = if document_id == "unique()" { appwrite_core::database::unique_id() } else { document_id.clone() };
    data.set(key("$id"), Value::from(id.as_str()));
    let mut catalog = Catalog::new(&db, &parents);
    write::prepare(api, &mut data, parents.collection.clone(), &mut catalog, privileged).await?;
    write::remove_readonly(api, &mut data, privileged);
    let mut document = Document::new(data)?;

    // `setPermissions()`: the caller's own, when none are given.
    let permissions = match write::permissions(context, permissions.clone())? {
        Some(permissions) => permissions,
        None => {
            let mut granted = Vec::new();
            if let Some(user) = context.roles_user().filter(|user| !user.id.is_empty())
                && !context.is_privileged()
            {
                let role = utopia_database::Role::user(&user.id, "");
                granted = vec![
                    utopia_database::Permission::read(&role),
                    utopia_database::Permission::update(&role),
                    utopia_database::Permission::delete(&role),
                ];
            }
            write::check_grants(context, &granted)?;
            granted
        }
    };
    document.put("$permissions", list(permissions.iter().map(|p| Value::from(p.as_str()))));

    if let Json::String(transaction_id) = &transaction_id {
        let transaction = staging::transaction(context, &db, transaction_id).await?;
        let not_ready = || Error::new(ErrorType::TransactionNotReady);
        let max = staging::check(context, &transaction, transaction_id, 1, not_ready)?;
        if !privileged {
            databases_db
                .authorize_create(&parents.table, &document, None)
                .await
                .map_err(|error| staging::refused(error, api, &collection_id))?;
        }
        let log = staging::log(&parents, &transaction, Some(&id), "create", document.array_copy());
        staging::stage(context, &db, transaction_id, vec![log], max).await?;
        let answer = staging::answer(api, &id, &collection_id, &database_id, &[document.as_array()]);
        let mut response = model::document(context, api, answer)?;
        response.set_status(StatusCode::CREATED);
        return Ok(response);
    }

    write::validate_timestamps(api, document.as_array(), &databases_db)?;
    let writes = write::writes(&parents.collection, &[document.as_array()], &mut catalog).await?;

    let table = parents.table.clone();
    let relationships = parents.has_relationships();
    let insert = databases_db.with_preserve_dates(true, async {
        let mut created: Vec<Document> = Vec::new();
        let mut collect = |(document, _): (Document, Option<Document>)| -> utopia_database::Result<()> {
            created.push(document);
            Ok(())
        };
        if relationships {
            // Each attempt writes a fresh copy: the database changes what it writes.
            let created = std::sync::Mutex::new(Vec::new());
            databases_db
                .with_transaction(|| {
                    let document = document.clone();
                    let (databases_db, table, created) = (&databases_db, &table, &created);
                    async move {
                        let mut written: Vec<Document> = Vec::new();
                        let mut collect = |(document, _): (Document, Option<Document>)| -> utopia_database::Result<()> {
                            written.push(document);
                            Ok(())
                        };
                        databases_db.create_documents(table, vec![document], BATCH_SIZE, Some(&mut collect)).await?;
                        *created.lock().unwrap_or_else(|e| e.into_inner()) = written;
                        Ok(())
                    }
                })
                .await?;
            return Ok(created.into_inner().unwrap_or_else(|e| e.into_inner()));
        }
        databases_db.create_documents(&table, vec![document.clone()], BATCH_SIZE, Some(&mut collect)).await?;
        Ok(created)
    });
    // Keep the nested relationship transaction off the stack through the receipt scopes.
    let commit = crate::readback::Commit::default();
    let slot = crate::readback::sample(context);
    let write = crate::receipt::record_with_commit(
        context,
        &parents,
        &databases_db,
        Box::pin(insert),
        |batch| batch.first(),
        Some(&id),
        commit.observer(context, slot.is_ok()),
    );
    let (created, snapshot) = if slot.is_ok() {
        crate::readback::with_nested(context, &parents.table, utopia_database::database::readback::capture(write)).await
    } else {
        (write.await, None)
    };
    let mut created = match created {
        Ok(created) => created,
        Err(error) => {
            let refusals = Refusals {
                api,
                db: &db,
                parents: &parents,
                collection_id: &collection_id,
                // A duplicate names the ID as given, `unique()` included.
                document_id: &document_id,
                any_authorization_message: true,
            };
            return Err(refusals.answer(error).await);
        }
    };
    let created = created.remove(0);

    let database_sequence = parents.database_sequence();
    context.resource_metric(write::METRIC_WRITES, writes.max(1), "database", parents.database.id(), &database_sequence);

    let created_id = created.id().to_owned();
    let (mut response, payload) = model::written(context, api, created)?;
    response.set_status(StatusCode::CREATED);
    commit.schedule(&mut response, slot, snapshot.filter(|row| row.is_target(&parents.table, &created_id)));
    context.events.event = Some(EVENT.to_owned());
    context.events.payload = Some(payload);
    context.events.sensitive = write::sensitive(&parents.collection);
    write::event(context, &parents, &database_id, &created_id);
    Ok(response)
}

fn key(name: &str) -> php_std::types::ArrayKey {
    php_std::types::ArrayKey::normalize(utopia_database::value::Str::from(name))
}
