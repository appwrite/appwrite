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
    param!("documentId", Uid, "Document ID."),
    param!("data", Field::DocumentData, "Document data as JSON object. Include all required fields of the document to be created or updated."),
    param!("permissions", Field::DocumentPermissions, "An array of permissions strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    param!("transactionId", Field::TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/documentsdb/:databaseId/collections/:collectionId/documents/:documentId",
    namespace: "documentsDB",
    name: "upsertDocumentsDBDocument",
    sdk: "upsertDocument",
    scopes: &["documentsdb.documents.write"],
    event: Some("databases.[databaseId].collections.[collectionId].documents.[documentId].upsert"),
    audit: Some(Audit { event: "document.upsert", resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{response.$id}" }),
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{response.$id}", ..LABELS },
    summary: "Upsert a document",
    description: "/docs/references/documentsdb/upsert-document.md",
    group: "documents",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "document")],
    request_examples: serde_json::json!({
        "upsert": {
            "summary": "Create or update document data",
            "value": {"data": {"username": "walter.obrien"}},
        },
    }),
    sdk_aliases: &[],
    serve: Php,
);
