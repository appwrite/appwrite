use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::http::database_fields::Field;
use crate::write::DELETE_LIMITS;
use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", Uid, "Database ID."),
    param!("collectionId", Uid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    param!("documentId", Uid, "Document ID."),
    param!("transactionId", Field::TransactionId, "Transaction ID for staging the operation."),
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
    labels: Labels { abuse: DELETE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}/document/{request.documentId}", ..LABELS },
    summary: "Delete document",
    description: "/docs/references/documentsdb/delete-document.md",
    group: "documents",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Php,
);
