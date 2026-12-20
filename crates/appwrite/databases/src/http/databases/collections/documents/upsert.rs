//! `PUT /v1/databases/:databaseId/collections/:collectionId/documents/:documentId`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};

use super::update;
use crate::write::WRITE_LIMITS;
use crate::{Api, DOCUMENTS_WRITE};

pub const ROUTE: Route = route!(
    PUT "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId",
    namespace: "databases",
    name: "upsertDocument",
    sdk: "upsertDocument",
    scopes: DOCUMENTS_WRITE,
    event: Some("databases.[databaseId].collections.[collectionId].documents.[documentId].upsert"),
    audit: ("document.upsert", "database/{request.databaseId}/collection/{request.collectionId}/document/{response.$id}"),
    abuse: WRITE_LIMITS,
    check_relationships: Api::Collections,
    usage: "database/{request.databaseId}/collection/{request.collectionId}/document/{response.$id}",
    action: action
);

async fn action(context: &mut Context) -> Result<Response> {
    update::save(context, Api::Collections, update::Operation::Upsert).await
}
