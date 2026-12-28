use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::databases::collections::documents::delete::delete;
use crate::http::databases::collections::documents::get::ProductTransactionId;
use crate::write::{DELETE_LIMITS, ProductWriteDatabaseId};
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", ProductWriteDatabaseId, "Database ID."),
    collection_id: param!("collectionId", Uid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    document_id: param!("documentId", Uid, "Document ID."),
    transaction_id: param!("transactionId", ProductTransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/documentsdb/:databaseId/collections/:collectionId/documents/:documentId",
    namespace: "documentsDB",
    name: "deleteDocumentsDBDocument",
    sdk: "deleteDocument",
    scopes: &["documentsdb.documents.write"],
    event: Some("databases.[databaseId].collections.[collectionId].documents.[documentId].delete"),
    audit: Some(Audit { event: "document.delete", resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{request.documentId}" }),
    groups: GROUPS,
    labels: Labels { abuse: DELETE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{request.documentId}", before_auth: Some(crate::write::before_auth), ..PRODUCT_LABELS },
    summary: "Delete document",
    description: "/docs/references/documentsdb/delete-document.md",
    group: "documents",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, document_id, transaction_id } = params;

    delete(context, Api::Documents, database_id, collection_id, document_id, transaction_id).await
}
