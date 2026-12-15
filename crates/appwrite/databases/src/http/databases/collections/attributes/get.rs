//! `GET /v1/databases/:databaseId/collections/:collectionId/attributes/:key`.

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use utopia_http::Response;

use crate::Api;
use crate::http::schema::Resource;

pub const ROUTE: Route = route!(
    GET "/v1/databases/:databaseId/collections/:collectionId/attributes/:key",
    namespace: "databases",
    name: "getAttribute",
    sdk: "getAttribute",
    scopes: &["collections.read"],
    usage: "database/{request.databaseId}/collection/{request.collectionId}",
    action: action
);

async fn action(context: &mut Context) -> Result<Response> {
    Resource::Attribute.get(context, Api::Collections).await
}
