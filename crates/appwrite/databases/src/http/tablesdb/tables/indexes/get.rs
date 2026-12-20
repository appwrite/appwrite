//! `GET /v1/tablesdb/:databaseId/tables/:tableId/indexes/:key`.

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use utopia_http::Response;

use crate::Api;
use crate::http::schema::Resource;

pub const ROUTE: Route = route!(
    GET "/v1/tablesdb/:databaseId/tables/:tableId/indexes/:key",
    namespace: "tablesDB",
    name: "getColumnIndex",
    sdk: "getIndex",
    scopes: &["tables.read", "collections.read", "indexes.read"],
    usage: "database/{request.databaseId}/table/{request.tableId}",
    action: action
);

async fn action(context: &mut Context) -> Result<Response> {
    Resource::Index.get(context, Api::Tables).await
}
