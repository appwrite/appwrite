//! `GET /v1/databases/:databaseId/collections/:collectionId/indexes`.

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use utopia_http::Response;

use crate::Api;
use crate::http::schema::Resource;

pub const ROUTE: Route = route!(
    GET "/v1/databases/:databaseId/collections/:collectionId/indexes",
    namespace: "databases",
    name: "listIndexes",
    sdk: "listIndexes",
    scopes: &["collections.read"],
    usage: "database/{request.databaseId}/collection/{request.collectionId}",
    action: action
);

async fn action(context: &mut Context) -> Result<Response> {
    Resource::Index.list(context, Api::Collections).await
}
