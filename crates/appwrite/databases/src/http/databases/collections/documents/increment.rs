//! `PATCH /v1/databases/:databaseId/collections/:collectionId/documents/:documentId/:attribute/increment`.

use utopia_http::{Method, Response};

use crate::http::databases::collections::documents::get::TransactionId;
use crate::http::databases::collections::documents::numeric::{self, Bound, Change, Delta, Mutation, ProjectKey};
use crate::write::{WRITE_LIMITS, WriteDatabaseId};
use crate::{Api, DOCUMENTS_WRITE, GROUPS, LABELS};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::params::SdkOptions;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, ok, params};

params! { Params {
    database_id: param!("databaseId", WriteDatabaseId, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID."),
    document_id: param!("documentId", ProjectUid, "Document ID."),
    attribute: param!("attribute", ProjectKey, "Attribute key."),
    value: param!("value", Delta, "Value to increment the attribute by. The value must be a number."),
    max: param!("max", Bound("100"), "Maximum value for the attribute. If the current value is greater than this value, an error will be thrown."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId/:attribute/increment",
    namespace: "databases",
    name: "incrementDocumentAttribute",
    sdk: "incrementDocumentAttribute",
    scopes: DOCUMENTS_WRITE,
    event: Some("databases.[databaseId].collections.[collectionId].documents.[documentId].update"),
    audit: Some(Audit { event: "documents.update", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels {
        usage_resource: "database/{request.databaseId}/collection/{request.collectionId}",
        abuse: WRITE_LIMITS,
        dry_run: true,
        log_refusals: true,
        before_auth: Some(crate::write::before_auth),
        before_abuse: Some(|context| Box::pin(crate::write::check_relationships(context, Api::Collections))),
        ..LABELS
    },
    summary: "Increment document attribute",
    description: "/docs/references/databases/increment-document-attribute.md",
    group: "documents",
    auth: &["Session", "JWT", "Admin", "Key"],
    params: Params,
    responses: &[ok!("document")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.incrementRowColumn" },
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        collection_id,
        document_id,
        attribute,
        value,
        max,
        // Staged changes return the delta before commit.
        transaction_id,
    } = params;

    let mutation =
        Mutation { database_id, collection_id, document_id, key: attribute, value, bound: max, transaction_id };

    numeric::change(context, Api::Collections, Change::Increment, mutation).await
}
