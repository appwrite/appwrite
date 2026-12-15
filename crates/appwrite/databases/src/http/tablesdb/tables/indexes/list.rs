//! `GET /v1/tablesdb/:databaseId/tables/:tableId/indexes`.

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use utopia_http::Response;

use crate::Api;
use crate::http::schema::Resource;

pub const ROUTE: Route = route!(
    GET "/v1/tablesdb/:databaseId/tables/:tableId/indexes",
    namespace: "tablesDB",
    name: "listColumnIndexes",
    sdk: "listIndexes",
    scopes: &["tables.read", "collections.read", "indexes.read"],
    usage: "database/{request.databaseId}/table/{request.tableId}",
    action: action
);

async fn action(context: &mut Context) -> Result<Response> {
    Resource::Index.list(context, Api::Tables).await
}
