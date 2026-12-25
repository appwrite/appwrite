use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{ProductData, ProductDocumentPermissions};
use crate::http::databases::collections::documents::get::ProductTransactionId;
use crate::http::databases::collections::documents::update::{Mutation, Operation, save};
use crate::write::{ProductWriteDatabaseId, WRITE_LIMITS};
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", ProductWriteDatabaseId, "Database ID."),
    collection_id: param!("collectionId", Uid, "Collection ID."),
    document_id: param!("documentId", Uid, "Document ID."),
    data: param!("data", ProductData, "Document data as JSON object. Include only fields and value pairs to be updated."),
    permissions: param!("permissions", ProductDocumentPermissions, "An array of permissions strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    transaction_id: param!("transactionId", ProductTransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/vectorsdb/:databaseId/collections/:collectionId/documents/:documentId",
    namespace: "vectorsDB",
    name: "updateVectorsDBDocument",
    sdk: "updateDocument",
    scopes: &["vectorsdb.documents.write"],
    event: Some("databases.[databaseId].collections.[collectionId].documents.[documentId].update"),
    audit: Some(Audit { event: "document.update", resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{response.$id}" }),
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{response.$id}", before_auth: Some(crate::write::before_auth), ..PRODUCT_LABELS },
    summary: "Update document",
    description: "/docs/references/vectorsdb/update-document.md",
    group: "documents",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "document")],
    request_examples: serde_json::json!({
        "update": {
            "summary": "Update document metadata",
            "value": {"data": {"metadata": {"name": "Updated document"}}},
        },
    }),
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, document_id, data, permissions, transaction_id } = params;

    let mutation = Mutation { database_id, collection_id, document_id, data, permissions, transaction_id };

    save(context, Api::Vectors, Operation::Update, mutation).await
}
