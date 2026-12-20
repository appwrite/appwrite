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
    param!("data", Field::DocumentData, "Document data as JSON object. Include only fields and value pairs to be updated."),
    param!("permissions", Field::DocumentPermissions, "An array of permissions strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    param!("transactionId", Field::TransactionId, "Transaction ID for staging the operation."),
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
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{response.$id}", ..LABELS },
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
    serve: Php,
);
