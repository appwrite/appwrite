//! `PATCH /v1/databases/:databaseId/collections/:collectionId/documents/:documentId/:attribute/increment`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};

use super::numeric;
use crate::write::WRITE_LIMITS;
use crate::{Api, DOCUMENTS_WRITE};

pub const ROUTE: Route = route!(
    PATCH "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId/:attribute/increment",
    namespace: "databases",
    name: "incrementDocumentAttribute",
    sdk: "incrementDocumentAttribute",
    scopes: DOCUMENTS_WRITE,
    event: Some("databases.[databaseId].collections.[collectionId].documents.[documentId].update"),
    audit: ("documents.update", "database/{request.databaseId}/collection/{request.collectionId}"),
    abuse: WRITE_LIMITS,
    check_relationships: Api::Collections,
    usage: "database/{request.databaseId}/collection/{request.collectionId}",
    action: action
);

async fn action(context: &mut Context) -> Result<Response> {
    numeric::change(context, Api::Collections, numeric::Change::Increment).await
}
