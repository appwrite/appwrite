use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::http::database_fields::Field;
use crate::write::WRITE_LIMITS;
use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", Uid, "Database ID."),
    param!("collectionId", Uid, "Collection ID."),
    param!("documents", Field::DocumentBatch(r#"[{"$id":"example1","username":"walter.obrien","email":"walter.obrien@example.com","fullName":"Walter O'Brien","age":30,"isAdmin":false}]"#), "Array of document data as JSON objects. May contain partial documents."),
    param!("transactionId", Field::TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/documentsdb/:databaseId/collections/:collectionId/documents",
    namespace: "documentsDB",
    name: "upsertDocumentsDBDocuments",
    sdk: "upsertDocuments",
    scopes: &["documentsdb.documents.write"],
    audit: Some(Audit { event: "document.create", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Upsert documents",
    description: "/docs/references/documentsdb/upsert-documents.md",
    group: "documents",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "documentList")],
    sdk_aliases: &[],
    serve: Php,
);
