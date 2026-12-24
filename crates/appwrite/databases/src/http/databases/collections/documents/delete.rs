//! `DELETE /v1/databases/:databaseId/collections/:collectionId/documents/:documentId`:
//! `Modules/Databases/Http/Databases/Collections/Documents/Delete.php`, which TablesDB's
//! `deleteRow` extends ([`delete`]).

use std::sync::Arc;

use serde_json::Value as Json;
use serde_json::value::RawValue;
use utopia_database::database::Hook;
use utopia_database::{Array, Document, Kind, Value};
use utopia_http::{Method, Response};

use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Error, ErrorType, Result, event};

use crate::api::Parents;
use crate::metadata::{Graph, Metadata};
use crate::staging;
use crate::unported::Unported;
use crate::write::{self, DELETE_LIMITS, RelatedUpdates};
use crate::{Api, DOCUMENTS_WRITE, GROUPS, LABELS, model};

use crate::http::databases::collections::documents::get::TransactionId;
use crate::write::WriteDatabaseId;
use appwrite_core::params;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::params::SdkOptions;

params! { Params {
    database_id: param!("databaseId", WriteDatabaseId, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    document_id: param!("documentId", ProjectUid, "Document ID."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId",
    namespace: "databases",
    name: "deleteDocument",
    sdk: "deleteDocument",
    scopes: DOCUMENTS_WRITE,
    event: Some("databases.[databaseId].collections.[collectionId].documents.[documentId].delete"),
    audit: Some(Audit { event: "document.delete", resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{request.documentId}" }),
    groups: GROUPS,
    labels: Labels {
        usage_resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{request.documentId}",
        abuse: DELETE_LIMITS,
        dry_run: true,
        before_auth: Some(crate::write::before_auth),
        before_abuse: Some(|context| Box::pin(crate::write::check_relationships(context, Api::Collections))),
        ..LABELS
    },
    summary: "Delete document",
    description: "/docs/references/databases/delete-document.md",
    group: "documents",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.deleteRow" },
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        collection_id,
        document_id,
        // A staged delete publishes its event at commit.
        transaction_id,
    } = params;

    delete(context, Api::Collections, database_id, collection_id, document_id, transaction_id).await
}

/// The event of a related document a delete changed.
const UPDATE: &str = "databases.[databaseId].collections.[collectionId].documents.[documentId].update";

/// `Documents\Delete::action()`: the document `documentId` (`rowId`) deleted, each of its
/// relationships' `onDelete` applied; staged in `transactionId` when one is named.
pub(crate) async fn delete(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: String,
    collection_id: String,
    document_id: String,
    transaction_id: Option<String>,
) -> Result<Response> {
    let timestamp = context.request_timestamp()?;
    let db = context.db()?;
    let parents = write::checked_parents(context, api, &db, &database_id, &collection_id).await?;
    let databases_db = write::open_write_database(context, &parents.database).await?;
    if transaction_id.is_some() && parents.has_relationships() {
        return Err(context.refuse(Unported::Transaction));
    }
    let graph = Graph::load(&db, &parents, true).await?;
    let metadata = Arc::new(Metadata::new(&database_id, api.context_attribute(), graph));
    databases_db.add_hook(Hook::decorator(metadata))?;

    if let Some(transaction_id) = &transaction_id {
        let transaction = staging::transaction(context, &db, transaction_id).await?;
        let known = staging::known(&db, &transaction).await?;
        if staging::staged_document(context, &databases_db, &known, &parents.table, &document_id).await?.is_empty() {
            return Err(api.not_found(&document_id));
        }
        let not_ready = || Error::new(ErrorType::TransactionNotReady);
        let max = staging::check(context, &transaction, transaction_id, 1, not_ready)?;
        // Whether the caller may delete the document is checked when the transaction commits.
        let log = staging::log(&parents, &transaction, Some(&document_id), "delete", Array::new());
        staging::stage(context, &db, transaction_id, vec![log], max).await?;
        // `$queueForEvents->reset()`.
        context.events().event = Some(String::new());
        return Ok(context.no_content());
    }

    // Read permission is not required to delete.
    let read = databases_db.get_document(&parents.table, &document_id, Vec::new(), false);
    let document = databases_db.authorization().skip(databases_db.skip_relationships(read)).await?;
    if document.is_empty() {
        return Err(api.not_found(&document_id));
    }

    let recorder = Arc::new(RelatedUpdates::default());
    let hook = recorder.hook();
    databases_db.add_hook(hook.clone())?;
    let delete =
        databases_db.with_request_timestamp(timestamp, databases_db.delete_document(&parents.table, &document_id));
    let deleted = crate::receipt::record_with_commit(
        context,
        &parents,
        &databases_db,
        delete,
        |_| None,
        crate::receipt::Row { id: Some(document.id()), ..Default::default() },
        |_, _| {},
    )
    .await;
    databases_db.remove_hook(&hook);
    let related = recorder.take();
    if let Err(error) = deleted {
        let pick = |document: ErrorType, row: ErrorType| if api == Api::Collections { document } else { row };
        if error.is_a(Kind::Conflict) {
            return Err(Error::new(pick(ErrorType::DocumentUpdateConflict, ErrorType::RowUpdateConflict)));
        }
        if error.is_a(Kind::Restricted) {
            return Err(Error::new(pick(ErrorType::DocumentDeleteRestricted, ErrorType::RowDeleteRestricted)));
        }
        if write::lost_lock(&error) {
            return Err(Error::contention(&error));
        }
        return Err(error.into());
    }

    let database_sequence = parents.database_sequence();
    context.resource_metric(write::METRIC_WRITES, 1, "database", parents.database.id(), &database_sequence);
    context.debug_operations(1);

    context.events().payload = Some(model::payload(api, document.clone()));
    context.events().sensitive = write::sensitive(&parents.collection);
    write::publish_event(context, &parents, &database_id, document.id());

    // The delete happened: failing to tell the related documents' subscribers must not fail it.
    related_updates(context, api, &db, &parents, related).await;

    Ok(context.no_content())
}

/// `triggerRelationshipUpdates()`: an update for each related document the delete changed, sent
/// to realtime now, with the document as its collection's model renders it.
async fn related_updates(
    context: &ActionContext<'_>,
    api: Api,
    db: &utopia_database::Database,
    parents: &Parents,
    related: Vec<Document>,
) {
    if related.is_empty() {
        return;
    }
    // Related documents carry their collection's internal ID: map it back through the two-way
    // relationships.
    let catalog = format!("database_{}", parents.database_sequence());
    let mut collections: Vec<(String, Document)> = Vec::new();
    for (_, attribute) in write::relationships(&parents.collection) {
        if !attribute.get("twoWay").is_some_and(Value::truthy) {
            continue;
        }
        let related_id = write::related_collection(&attribute);
        let read = db.authorization().skip(db.get_document(&catalog, &related_id, Vec::new(), false)).await;
        let collection = match read {
            Ok(collection) if !collection.is_empty() => collection,
            Ok(_) => continue,
            Err(error) => {
                tracing::warn!(%error, "Failed to publish relationship updates");
                return;
            }
        };
        let table = format!("{catalog}_collection_{}", appwrite_core::database::documents::sequence_text(&collection));
        match collections.iter_mut().find(|(t, _)| *t == table) {
            Some(entry) => entry.1 = collection,
            None => collections.push((table, collection)),
        }
    }
    for mut peer in related {
        let Some((_, collection)) = collections.iter().find(|(table, _)| table == peer.collection()) else {
            continue;
        };
        peer.put("$databaseId", Value::from(parents.database.id()));
        peer.put(api.context_attribute(), Value::from(collection.id()));
        let mut filtered = peer.clone();
        model::filter(api, &mut filtered, model::Kind::Document);
        let content = utopia_database::value::to_plain(&Value::Array(filtered.array_copy()));
        let payload = content.to_json();
        let params: Vec<(String, String)> = [
            ("databaseId", parents.database.id()),
            ("collectionId", collection.id()),
            ("tableId", collection.id()),
            ("documentId", peer.id()),
            ("rowId", peer.id()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
        let context_of = write::database_context_of(parents, collection);
        let Ok(events) = event::generate_database_events(UPDATE, &params, Some(&context_of.kind)) else { continue };
        let Some(target) = events.first().and_then(|first| {
            event::database_realtime_target(
                first,
                &context_of.id,
                &payload,
                &context_of.collection_read,
                context_of.document_security,
            )
        }) else {
            continue;
        };
        // `getRealtimePayload()`: the related collection's relationships left out.
        let sensitive = write::sensitive(collection);
        let trimmed = match &payload {
            Json::Object(fields) => {
                let kept: serde_json::Map<String, Json> = fields
                    .iter()
                    .filter(|(k, _)| !sensitive.contains(k))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                if kept.is_empty() { Json::Array(Vec::new()) } else { Json::Object(kept) }
            }
            other => other.clone(),
        };
        let text = php_std::json::to_string(&trimmed, php_std::json::Flags::UNESCAPED_UNICODE)
            .unwrap_or_else(|_| "[]".to_owned());
        let Ok(raw) = RawValue::from_string(text) else { continue };
        let Some(message) = event::realtime_message(&context.project().id, &target, None, &events, &raw) else {
            continue;
        };
        if let Err(error) = context.publish_realtime(&message).await {
            tracing::warn!(%error, "realtime publish failed");
        }
    }
}
