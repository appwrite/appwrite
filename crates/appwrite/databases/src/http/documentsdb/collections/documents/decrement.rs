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
    param!("value", Field::AttributeValue, "Value to decrement the attribute by. The value must be a number."),
    param!("min", Field::AttributeBound("0"), "Minimum value for the attribute. If the current value is lesser than this value, an exception will be thrown."),
    param!("transactionId", Field::TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/documentsdb/:databaseId/collections/:collectionId/documents/:documentId/:attribute/decrement",
    namespace: "documentsDB",
    name: "decrementDocumentsDBDocumentAttribute",
    sdk: "decrementDocumentAttribute",
    scopes: &["documentsdb.documents.write"],
    event: Some("documentsdb.[databaseId].collections.[collectionId].documents.[documentId].update"),
    audit: Some(Audit { event: "documents.update", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Decrement document attribute",
    description: "/docs/references/documentsdb/decrement-document-attribute.md",
    group: "documents",
    auth: &["Session", "JWT", "Admin", "Key"],
    params: Params,
    responses: &[(200, "document")],
    serve: Php,
);
