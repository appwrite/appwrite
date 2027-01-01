use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::DocumentBatch;
use crate::http::databases::collections::documents::bulk::{Target, upsert};
use crate::http::databases::collections::documents::get::TransactionId;
use crate::write::{WRITE_LIMITS, WriteDatabaseId};
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", WriteDatabaseId, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID."),
    documents: param!("documents", DocumentBatch(r#"[{"$id":"example1","username":"walter.obrien","email":"walter.obrien@example.com","fullName":"Walter O'Brien","age":30,"isAdmin":false}]"#), "Array of document data as JSON objects. May contain partial documents."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/databases/:databaseId/collections/:collectionId/documents",
    namespace: "databases",
    name: "upsertDocuments",
    sdk: "upsertDocuments",
    scopes: &["documents.write"],
    audit: Some(Audit { event: "document.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", before_auth: Some(crate::write::bulk_before_auth), ..LABELS },
    summary: "Upsert documents",
    description: "/docs/references/databases/upsert-documents.md",
    group: "documents",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "documentList")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.upsertRows" },
    sdk_aliases: &[],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, documents, transaction_id } = params;
    let target = Target { database_id, collection_id, transaction_id };
    upsert(context, Api::Collections, target, documents).await
}
