use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::DocumentBatch;
use crate::http::databases::collections::documents::bulk::{Target, upsert};
use crate::http::databases::collections::documents::get::ProductTransactionId;
use crate::write::{ProductWriteDatabaseId, WRITE_LIMITS};
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", ProductWriteDatabaseId, "Database ID."),
    collection_id: param!("collectionId", Uid, "Collection ID."),
    documents: param!("documents", DocumentBatch(super::super::DOCUMENTS_EXAMPLE), "Array of document data as JSON objects. May contain partial documents."),
    transaction_id: param!("transactionId", ProductTransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/documentsdb/:databaseId/collections/:collectionId/documents",
    namespace: "documentsDB",
    name: "upsertDocumentsDBDocuments",
    sdk: "upsertDocuments",
    scopes: &["documentsdb.documents.write"],
    audit: Some(Audit { event: "document.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", before_auth: Some(crate::write::bulk_before_auth), ..PRODUCT_LABELS },
    summary: "Upsert documents",
    description: "/docs/references/documentsdb/upsert-documents.md",
    group: "documents",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "documentList")],
    sdk_aliases: &[],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, documents, transaction_id } = params;
    let target = Target { database_id, collection_id, transaction_id };
    upsert(context, Api::Documents, target, documents).await
}
