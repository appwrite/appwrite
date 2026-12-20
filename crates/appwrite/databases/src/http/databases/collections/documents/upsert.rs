//! `PUT /v1/databases/:databaseId/collections/:collectionId/documents/:documentId`.

use crate::http::database_fields::Field;
use crate::http::databases::collections::documents::update::{Mutation, Operation, save};
use crate::write::CustomId;
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use serde_json::Value as Json;

use crate::http::database_fields::{DocumentData, DocumentPermissions};
use crate::http::databases::collections::documents::get::TransactionId;
use crate::write::{WRITE_LIMITS, WriteDatabaseId};
use crate::{Api, DOCUMENTS_WRITE, GROUPS, LABELS};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::params::SdkOptions;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

/// Document upserts also accept unique(). Row upserts require an existing UID format.
pub struct DocumentId;

impl Parameter for DocumentId {
    fn metadata(&self) -> Json {
        Field::ProjectCustomId.metadata()
    }
}

impl Input for DocumentId {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let db = context.db()?;
        context.required_str(name, &CustomId(db.max_uid_length()))
    }
}

params! { Params {
    database_id: param!("databaseId", WriteDatabaseId, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID."),
    document_id: param!("documentId", DocumentId, "Document ID."),
    data: param!("data", DocumentData(r#"{"username":"walter.obrien","email":"walter.obrien@example.com","fullName":"Walter O'Brien","age":30,"isAdmin":false}"#), "Document data as JSON object. Include all required attributes of the document to be created or updated."),
    permissions: param!("permissions", DocumentPermissions, "An array of permissions strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId",
    namespace: "databases",
    name: "upsertDocument",
    sdk: "upsertDocument",
    scopes: DOCUMENTS_WRITE,
    event: Some("databases.[databaseId].collections.[collectionId].documents.[documentId].upsert"),
    audit: Some(Audit { event: "document.upsert", resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{response.$id}" }),
    groups: GROUPS,
    labels: Labels {
        usage_resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{response.$id}",
        abuse: WRITE_LIMITS,
        dry_run: true,
        before_auth: Some(crate::write::before_auth),
        before_abuse: Some(|context| Box::pin(crate::write::check_relationships(context, Api::Collections))),
        ..LABELS
    },
    summary: "Upsert a document",
    description: "/docs/references/databases/upsert-document.md",
    group: "documents",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "document")],
    request_examples: serde_json::json!({
        "upsert": {
            "summary": "Create or update document data",
            "value": {
                "data": {
                    "username": "walter.obrien",
                    "email": "walter.obrien@example.com",
                    "fullName": "Walter O'Brien",
                    "age": 30,
                    "isAdmin": false
                }
            }
        }
    }),
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.upsertRow" },
    sdk_aliases: &[],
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

    save(context, Api::Collections, Operation::Upsert, mutation).await
}
