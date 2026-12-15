//! `GET /v1/databases/:databaseId/collections`.

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use utopia_http::Response;

use crate::Api;
use crate::http::schema::Resource;

pub const ROUTE: Route = route!(
    GET "/v1/databases/:databaseId/collections",
    namespace: "databases",
    name: "listCollections",
    sdk: "listCollections",
    scopes: &["collections.read"],
    usage: "database/{request.databaseId}",
    action: action
);

async fn action(context: &mut Context) -> Result<Response> {
    Resource::Collection.list(context, Api::Collections).await
}
