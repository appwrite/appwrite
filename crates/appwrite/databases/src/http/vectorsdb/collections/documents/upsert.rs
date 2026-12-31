use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{ProductData, ProductDocumentPermissions};
use crate::http::databases::collections::documents::get::ProductTransactionId;
use crate::http::databases::collections::documents::update::{Mutation, Operation, save};
use crate::http::databases::collections::documents::upsert::DocumentId;
use crate::write::{ProductWriteDatabaseId, WRITE_LIMITS};
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", ProductWriteDatabaseId, "Database ID."),
    collection_id: param!("collectionId", Uid, "Collection ID."),
    document_id: param!("documentId", DocumentId, "Document ID."),
    data: param!("data", ProductData, "Document data as JSON object. Include all required fields of the document to be created or updated."),
    permissions: param!("permissions", ProductDocumentPermissions, "An array of permissions strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    transaction_id: param!("transactionId", ProductTransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/vectorsdb/:databaseId/collections/:collectionId/documents/:documentId",
    namespace: "vectorsDB",
    name: "upsertVectorsDBDocument",
    sdk: "upsertDocument",
    scopes: &["vectorsdb.documents.write"],
    event: Some("databases.[databaseId].collections.[collectionId].documents.[documentId].upsert"),
    audit: Some(Audit { event: "document.upsert", resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{response.$id}" }),
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{response.$id}", before_auth: Some(crate::write::before_auth), ..PRODUCT_LABELS },
    summary: "Upsert a document",
    description: "/docs/references/vectorsdb/upsert-document.md",
    group: "documents",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "document")],
    request_examples: serde_json::json!({
        "upsert": {
            "summary": "Create or update a document in a four-dimensional collection",
            "value": {"data": {"embeddings": [0.12, -0.55, 0.88, 1.02], "metadata": {"name": "Example document"}}},
        },
    }),
    sdk_aliases: &[],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, document_id, data, permissions, transaction_id } = params;

    let mutation = Mutation { database_id, collection_id, document_id, data, permissions, transaction_id };

    save(context, Api::Vectors, Operation::Upsert, mutation).await
}
