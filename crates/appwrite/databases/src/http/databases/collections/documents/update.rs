//! `PATCH /v1/databases/:databaseId/collections/:collectionId/documents/:documentId`:
//! `Modules/Databases/Http/Databases/Collections/Documents/Update.php`, which TablesDB's
//! `updateRow` extends ([`save`]).

use crate::api;
use crate::http::database_fields::{DocumentData, DocumentPermissions};
use crate::http::databases::collections::documents::get::TransactionId;
use crate::metadata::{Graph, Metadata};
use crate::model;
use crate::related;
use crate::staging;
use crate::unported::Unported;
use crate::write::{self, Catalog, Refusals};
use crate::write::{WRITE_LIMITS, WriteDatabaseId};
use crate::{Api, DOCUMENTS_WRITE, GROUPS, LABELS};
use appwrite_core::Error;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::params::SdkOptions;
use appwrite_core::platform::{ActionContext, Audit, BoxFuture, Labels, Route};
use appwrite_core::{Result, params};
use http::StatusCode;
use serde_json::Value as Json;
use std::sync::Arc;
use utopia_database::database::Hook;
use utopia_database::value::list;
use utopia_database::{Array, Database, Document, Permission, Role, Value};
use utopia_http::{Method, Response};

params! { Params {
    database_id: param!("databaseId", WriteDatabaseId, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID."),
    document_id: param!("documentId", ProjectUid, "Document ID."),
    data: param!("data", DocumentData(r#"{"username":"walter.obrien","email":"walter.obrien@example.com","fullName":"Walter O'Brien","age":33,"isAdmin":false}"#), "Document data as JSON object. Include only attribute and value pairs to be updated."),
    permissions: param!("permissions", DocumentPermissions, "An array of permissions strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId",
    namespace: "databases",
    name: "updateDocument",
    sdk: "updateDocument",
    scopes: DOCUMENTS_WRITE,
    event: Some("databases.[databaseId].collections.[collectionId].documents.[documentId].update"),
    audit: Some(Audit { event: "document.update", resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{response.$id}" }),
    groups: GROUPS,
    labels: Labels {
        usage_resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{response.$id}",
        abuse: WRITE_LIMITS,
        dry_run: true,
        before_auth: Some(crate::write::before_auth),
        before_abuse: Some(|context| Box::pin(crate::write::check_relationships(context, Api::Collections))),
        ..LABELS
    },
    summary: "Update document",
    description: "/docs/references/databases/update-document.md",
    group: "documents",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "document")],
    request_examples: serde_json::json!({
        "update": {
            "summary": "Update document data",
            "value": {
                "data": {
                    "username": "walter.obrien"
                }
            }
        }
    }),
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.updateRow" },
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        collection_id,
        document_id,
        data,
        permissions,
        // A staged change is visible through its transaction.
        transaction_id,
    } = params;

    let mutation = Mutation { database_id, collection_id, document_id, data, permissions, transaction_id };

    save(context, Api::Collections, Operation::Update, mutation).await
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operation {
    Update,
    Upsert,
}

pub(crate) struct Mutation {
    pub database_id: String,
    pub collection_id: String,
    pub document_id: String,
    pub data: Json,
    pub permissions: Option<Vec<String>>,
    pub transaction_id: Option<String>,
}

pub(crate) fn save<'a>(
    context: &'a mut ActionContext<'_>,
    api: Api,
    operation: Operation,
    mutation: Mutation,
) -> BoxFuture<'a, Result<Response>> {
    Box::pin(save_document(context, api, operation, mutation))
}

async fn save_document(
    context: &mut ActionContext<'_>,
    api: Api,
    operation: Operation,
    mutation: Mutation,
) -> Result<Response> {
    let Mutation { database_id, collection_id, document_id, data, permissions, transaction_id } = mutation;
    let db = context.db()?;
    let timestamp = context.request_timestamp()?;

    let mut data = write::data(&data);
    if data.is_empty() && permissions.is_none() {
        return Err(Error::new(match api {
            Api::Collections | Api::Documents | Api::Vectors => appwrite_core::ErrorType::DocumentMissingPayload,
            Api::Tables => appwrite_core::ErrorType::RowMissingPayload,
        }));
    }

    let parents = write::checked_parents(context, api, &db, &database_id, &collection_id).await?;
    if transaction_id.is_some() && parents.has_relationships() {
        return Err(context.refuse(Unported::Transaction));
    }
    let relationship_keys = write::sensitive(&parents.collection);
    if transaction_id.is_none() {
        write::parse_operators(&mut data, &relationship_keys)?;
    }

    let databases_db = write::open_write_database(context, &parents.database).await?;
    let graph = Graph::load(&db, &parents, true).await?;
    let metadata = Arc::new(Metadata::new(&database_id, api.context_attribute(), graph));
    databases_db.add_hook(Hook::decorator(metadata.clone()))?;

    if operation == Operation::Upsert && databases_db.adapter().upserts().is_none() {
        return Err(context.refuse(Unported::UpsertAdapter));
    }

    // Only PATCH requires an existing document. PUT reads it only to inherit permissions.
    let caller_provided = permissions.is_some();
    let mut transaction = Document::empty();
    let mut known = Vec::new();
    let document = if let Some(transaction_id) = &transaction_id {
        transaction = staging::transaction(context, &db, transaction_id).await?;
        if operation == Operation::Update || !caller_provided {
            known = staging::known(&db, &transaction).await?;
            staging::staged_document(context, &databases_db, &known, &parents.table, &document_id).await?
        } else {
            Document::default()
        }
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
    let mut defaults = Vec::new();
    let permissions = match write::permissions(context, permissions)? {
        Some(permissions) => Some(permissions),
        None if document.is_empty() => {
            if let Some(user) = context.roles_user().filter(|user| !user.id.is_empty() && user.id != "0") {
                let role = Role::user(&user.id, "");
                defaults = vec![Permission::read(&role), Permission::update(&role), Permission::delete(&role)];
            }
            // Empty ones are not staged: a new document has none either way.
            (transaction_id.is_none() || !defaults.is_empty()).then(|| defaults.clone())
        }
        None => None,
    };

    let privileged = api::trusted(context);
    data.set(key("$id"), Value::from(document_id.as_str()));
    data.remove(&key("$permissions"));
    if let Some(permissions) = &permissions {
        data.set(key("$permissions"), list(permissions.iter().map(|p| Value::from(p.as_str()))));
    }
    let mut catalog = Catalog::new(&db, &parents);
    if !privileged {
        related::check_data(api, parents.collection.clone(), &data, false, &mut catalog).await?;
    }
    write::prepare(api, &mut data, parents.collection.clone(), &mut catalog, privileged).await?;
    write::remove_readonly(api, &mut data, privileged);
    let new_document = Document::new(data.clone())?;
    let date_sent = new_document.updated_at().is_some();

    let writes = write::writes(&parents.collection, &[&data], &mut catalog).await?;
    let database_sequence = parents.database_sequence();
    context.resource_metric(api.writes_metric(), writes.max(1), "database", parents.database.id(), &database_sequence);

    if let Some(transaction_id) = &transaction_id {
        let not_ready = || Error::new(appwrite_core::ErrorType::TransactionNotReady);
        let max = staging::check(context, api, &transaction, transaction_id, 1, not_ready)?;
        if !privileged {
            // An upsert's right to create or update the document is left to the commit, as in PHP.
            match operation {
                Operation::Update => {
                    let owner = (api, collection_id.as_str());
                    let view =
                        staging::staged_view(context, &databases_db, &known, &parents, owner, &document_id).await?;
                    let old = view.as_ref().unwrap_or(&document);
                    databases_db.authorize_update(&parents.table, old, &new_document, None).await
                }
                Operation::Upsert => databases_db.authorize_grants(&parents.table, &new_document, None).await,
            }
            .map_err(|error| staging::refused(error, api, &collection_id))?;
        }
        let action = match operation {
            Operation::Update => "update",
            Operation::Upsert => "upsert",
        };
        let mut log = staging::log(&parents, &transaction, Some(&document_id), action, data.clone());
        // Marks the permissions in the data as the default ones, which are for a new document.
        log.put("$permissions", list(defaults.iter().map(|p| Value::from(p.as_str()))));
        staging::stage(context, &db, transaction_id, vec![log], max).await?;
        // A patch answers with the whole document, an upsert with what it was sent and the permissions it keeps.
        let current = match operation {
            Operation::Update => document.array_copy(),
            Operation::Upsert => {
                let mut current = Array::new();
                current.set(key("$permissions"), list(document.permissions()?.iter().map(|p| Value::from(p.as_str()))));
                current
            }
        };
        let answer = staging::answer(api, &document_id, &collection_id, &database_id, &[&current, &data]);
        // `$queueForEvents->reset()`.
        context.events().event = Some(String::new());
        let mut response = model::render_document(context.render(), api, answer)?;
        if operation == Operation::Upsert {
            response.set_status(StatusCode::CREATED);
        }
        return Ok(response);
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
                crate::receipt::Row { date_sent, ..Default::default() },
                commit.observer(context, slot.is_ok()),
            );
            let (result, snapshot) = if slot.is_ok() {
                let capture = async {
                    match api {
                        Api::Tables => {
                            utopia_database::database::readback::capture_update_row(
                                &parents.table,
                                document.id(),
                                write,
                            )
                            .await
                        }
                        Api::Collections | Api::Documents | Api::Vectors => {
                            utopia_database::database::readback::capture_update(write).await
                        }
                    }
                };
                crate::readback::capture_nested(context.extension(), &parents.table, capture).await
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
                Default::default(),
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
        Err(error) if write::lost_lock(&error) => return Err(Error::contention(&error)),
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

    let mut updated = if operation == Operation::Upsert && updated.is_empty() {
        databases_db.get_document(&parents.table, &document_id, Vec::new(), false).await?
    } else {
        updated
    };
    if !privileged {
        metadata.strip(&parents.table, &mut updated);
    }
    let updated_id = updated.id().to_owned();
    let (mut response, payload) = model::render_written(context.render(), api, updated)?;
    if let Some((commit, slot, snapshot)) = readback {
        commit.schedule(&mut response, slot, snapshot.filter(|row| row.is_target(&parents.table, &updated_id)));
    }
    context.events().payload = Some(payload);
    context.events().sensitive = relationship_keys;
    write::publish_event(context, &parents, &database_id, &updated_id);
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
