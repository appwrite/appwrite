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
    param!("attribute", Field::KeyWithEmptyDefault, "Attribute key."),
    param!("value", Field::AttributeValue, "Value to increment the attribute by. The value must be a number."),
    param!("max", Field::AttributeBound("100"), "Maximum value for the attribute. If the current value is greater than this value, an error will be thrown."),
    param!("transactionId", Field::TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/documentsdb/:databaseId/collections/:collectionId/documents/:documentId/:attribute/increment",
    namespace: "documentsDB",
    name: "incrementDocumentsDBDocumentAttribute",
    sdk: "incrementDocumentAttribute",
    scopes: &["documentsdb.documents.write"],
    event: Some("documentsdb.[databaseId].collections.[collectionId].documents.[documentId].update"),
    audit: Some(Audit { event: "documents.update", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Increment document attribute",
    description: "/docs/references/documentsdb/increment-document-attribute.md",
    group: "documents",
    auth: &["Session", "JWT", "Admin", "Key"],
    params: Params,
    responses: &[(200, "document")],
    serve: Php,
);
