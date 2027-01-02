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
use utopia_http::{Method, Response};

use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::unported::refuse;
use appwrite_core::{Error, ErrorType, Result};

use crate::api;
use crate::metadata::{Graph, Metadata};
use crate::related;
use crate::staging;
use crate::unported::Unported;
use crate::write::{self, Catalog, Refusals, WRITE_LIMITS};
use crate::{Api, DOCUMENTS_WRITE, GROUPS, LABELS, model};

use crate::http::database_fields::{DocumentData, DocumentPermissions};
use crate::http::databases::collections::documents::get::TransactionId;
use crate::write::WriteDatabaseId;
use appwrite_core::params;
use appwrite_core::platform::params::SdkParameter::{Optional, Required};
use appwrite_core::platform::params::{ProjectUid, SdkMethod, SdkOptions};

use crate::http::database_fields::Field;
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter, SdkDeprecation};

pub struct CreateId;

impl Parameter for CreateId {
    fn metadata(&self) -> Json {
        let mut field = Field::ProjectCustomId.metadata();
        field["optional"] = Json::Bool(true);
        field
    }
}

impl Input for CreateId {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let db = context.db()?;
        Ok(context.optional_str(name, "", &write::CustomId(db.max_uid_length()))?.unwrap_or_default())
    }
}

/// [`CreateId`] checked by `new CustomId()`, as DocumentsDB and VectorsDB take it.
pub struct ProductCreateId;

impl Parameter for ProductCreateId {
    fn metadata(&self) -> Json {
        Field::CreateDocumentId.metadata()
    }
}

impl Input for ProductCreateId {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &appwrite_core::validators::CustomId)?.unwrap_or_default())
    }
}

/// Bulk creates still run on PHP. Decline before validating the transaction, as before.
pub struct BulkInput(pub &'static str);

impl Parameter for BulkInput {
    fn metadata(&self) -> Json {
        Field::CreateDocuments(self.0).metadata()
    }
}

impl Input for BulkInput {
    type Output = ();

    fn read(&self, context: &mut Context, name: &str) -> Result<()> {
        if context.param(name).is_some_and(php_std::value::truthy) {
            return Err(refuse(context, Unported::Bulk));
        }
        Ok(())
    }
}

params! { Params {
    database_id: param!("databaseId", WriteDatabaseId, "Database ID."),
    document_id: param!("documentId", CreateId, "Document ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection). Make sure to define attributes before creating documents."),
    data: param!("data", DocumentData(r#"{"username":"walter.obrien","email":"walter.obrien@example.com","fullName":"Walter O'Brien","age":30,"isAdmin":false}"#), "Document data as JSON object."),
    permissions: param!("permissions", DocumentPermissions, "An array of permissions strings. By default, only the current user is granted all permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    documents: param!("documents", BulkInput(r#"[{"$id":"example1","username":"walter.obrien","email":"walter.obrien@example.com","fullName":"Walter O'Brien","age":30,"isAdmin":false}]"#), "Array of documents data as JSON objects."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases/:databaseId/collections/:collectionId/documents",
    namespace: "databases",
    name: "createDocument",
    sdk: "createDocument",
    scopes: DOCUMENTS_WRITE,
    event: None,
    audit: Some(Audit { event: "document.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels {
        usage_resource: "database/{request.databaseId}/collection/{request.collectionId}",
        abuse: WRITE_LIMITS,
        dry_run: true,
        before_auth: Some(crate::write::before_auth),
        before_abuse: Some(|context| Box::pin(crate::write::check_relationships(context, Api::Collections))),
        ..LABELS
    },
    summary: "Create document",
    description: "/docs/references/databases/create-document.md",
    group: "documents",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "document")],
    sdk_options: SdkOptions::Overloads {
        deprecated: Some(SdkDeprecation { since: "1.8.0", replacement: "tablesDB.createRow" }),
        summary: None,
        parameters: &[
            Required("databaseId"), Required("collectionId"), Required("documentId"), Required("data"),
            Optional("permissions"), Optional("transactionId"),
        ],
        additional: &[SdkMethod {
            deprecated: Some(SdkDeprecation { since: "1.8.0", replacement: "tablesDB.createRows" }),
            name: "createDocuments",
            summary: "Create documents",
            description: "/docs/references/databases/create-documents.md",
            auth: &["Admin", "Key"],
            parameters: &[Required("databaseId"), Required("collectionId"), Required("documents"), Optional("transactionId")],
            responses: &[(201, "documentList")],
        }],
    },
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        document_id,
        collection_id,
        data,
        permissions,
        // Bulk input has already been declined.
        documents: (),
        transaction_id,
    } = params;

    let creation = Creation { database_id, collection_id, document_id, data, permissions, transaction_id };

    create(context, Api::Collections, creation).await
}

/// The event the action sets.
const EVENT: &str = "databases.[databaseId].collections.[collectionId].documents.[documentId].create";

pub(crate) struct Creation {
    pub database_id: String,
    pub collection_id: String,
    pub document_id: String,
    pub data: Json,
    pub permissions: Option<Vec<String>>,
    pub transaction_id: Option<String>,
}

/// `Documents\Create::action()` for one document: `data` created as `documentId` (`rowId`), with
/// `permissions`, or all of them for the caller when none are given; staged in `transactionId`
/// when one is named.
pub(crate) async fn create(context: &mut ActionContext<'_>, api: Api, creation: Creation) -> Result<Response> {
    let Creation { database_id, collection_id, document_id, data, permissions, transaction_id } = creation;
    let db = context.db()?;
    let mut data = write::data(&data);
    let (missing, noun) = match api {
        Api::Collections | Api::Documents | Api::Vectors => (ErrorType::DocumentMissingData, "Document"),
        Api::Tables => (ErrorType::RowMissingData, "Row"),
    };
    // `getSupportForEmptyDocument()`.
    if data.is_empty() && api != Api::Documents {
        return Err(Error::new(missing));
    }
    // PHP's `empty()`.
    if matches!(document_id.as_str(), "" | "0") {
        return Err(Error::with_message(
            missing,
            format!("{noun} ID is required when creating a single {}.", noun.to_lowercase()),
        ));
    }

    let parents = write::checked_parents(context, api, &db, &database_id, &collection_id).await?;
    // A key can stage scalar fields without consulting the transaction's
    // related rows. Leave nested ID generation and staged authorization to PHP.
    if transaction_id.is_some()
        && parents.has_relationships()
        && (!context.is_key()
            || write::relationships(&parents.collection).iter().any(|(name, _)| data.contains_key(&key(name))))
    {
        return Err(context.refuse(Unported::Transaction));
    }
    let databases_db = write::open_write_database(context, &parents.database).await?;
    let graph = Graph::load(&db, &parents, true).await?;
    let metadata = Arc::new(Metadata::new(&database_id, api.context_attribute(), graph));
    databases_db.add_hook(Hook::decorator(metadata.clone()))?;

    let privileged = api::trusted(context);
    data.set(key("$collection"), Value::from(parents.collection.id()));
    let id = if document_id == "unique()" { appwrite_core::database::unique_id() } else { document_id.clone() };
    data.set(key("$id"), Value::from(id.as_str()));
    let mut catalog = Catalog::new(&db, &parents);
    if !privileged {
        related::check_data(api, parents.collection.clone(), &data, true, &mut catalog).await?;
    }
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

    if let Some(transaction_id) = &transaction_id {
        let transaction = staging::transaction(context, &db, transaction_id).await?;
        let not_ready = || Error::new(ErrorType::TransactionNotReady);
        let max = staging::check(context, api, &transaction, transaction_id, 1, not_ready)?;
        if !privileged {
            databases_db
                .authorize_create(&parents.table, &document, None)
                .await
                .map_err(|error| staging::refused(error, api, &collection_id))?;
        }
        let log = staging::log(&parents, &transaction, Some(&id), "create", document.array_copy());
        staging::stage(context, &db, transaction_id, vec![log], max).await?;
        let answer = staging::answer(api, &id, &collection_id, &database_id, &[document.as_array()]);
        let mut response = model::render_document(context.render(), api, answer)?;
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
        crate::receipt::Row { id: Some(&id), ..Default::default() },
        commit.observer(context, slot.is_ok()),
    );
    let (created, snapshot) = if slot.is_ok() {
        crate::readback::capture_nested(
            context.extension(),
            &parents.table,
            utopia_database::database::readback::capture(write),
        )
        .await
    } else {
        (write.await, None)
    };
    let mut created = match created {
        Ok(created) => created,
        Err(error) if write::lost_lock(&error) => return Err(Error::contention(&error)),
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
    let mut created = created.remove(0);
    if !privileged {
        metadata.strip(&parents.table, &mut created);
    }

    let database_sequence = parents.database_sequence();
    context.resource_metric(api.writes_metric(), writes.max(1), "database", parents.database.id(), &database_sequence);

    let created_id = created.id().to_owned();
    let (mut response, payload) = model::render_written(context.render(), api, created)?;
    response.set_status(StatusCode::CREATED);
    commit.schedule(&mut response, slot, snapshot.filter(|row| row.is_target(&parents.table, &created_id)));
    context.events().event = Some(EVENT.to_owned());
    context.events().payload = Some(payload);
    context.events().sensitive = write::sensitive(&parents.collection);
    write::publish_event(context, &parents, &database_id, &created_id);
    Ok(response)
}

fn key(name: &str) -> php_std::types::ArrayKey {
    php_std::types::ArrayKey::normalize(utopia_database::value::Str::from(name))
}
