use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::databases::collections::documents::get::ProductTransactionId;
use crate::http::databases::collections::documents::numeric::{self, Change, Delta, Mutation, ProductBound};
use crate::http::schema::NamedKey;
use crate::write::{ProductWriteDatabaseId, WRITE_LIMITS};
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", ProductWriteDatabaseId, "Database ID."),
    collection_id: param!("collectionId", Uid, "Collection ID."),
    document_id: param!("documentId", Uid, "Document ID."),
    attribute: param!("attribute", NamedKey, "Attribute key."),
    value: param!("value", Delta, "Value to decrement the attribute by. The value must be a number."),
    min: param!("min", ProductBound("0"), "Minimum value for the attribute. If the current value is lesser than this value, an exception will be thrown."),
    transaction_id: param!("transactionId", ProductTransactionId, "Transaction ID for staging the operation."),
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
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", before_auth: Some(crate::write::before_auth), ..PRODUCT_LABELS },
    summary: "Decrement document attribute",
    description: "/docs/references/documentsdb/decrement-document-attribute.md",
    group: "documents",
    auth: &["Session", "JWT", "Admin", "Key"],
    params: Params,
    responses: &[(200, "document")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, document_id, attribute, value, min, transaction_id } = params;

    let mutation =
        Mutation { database_id, collection_id, document_id, key: attribute, value, bound: min, transaction_id };

    numeric::change(context, Api::Documents, Change::Decrement, mutation).await
}
