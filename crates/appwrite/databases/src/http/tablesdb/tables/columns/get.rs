//! `GET /v1/tablesdb/:databaseId/tables/:tableId/columns/:key`.

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use utopia_http::Response;

use crate::Api;
use crate::http::schema::Resource;

pub const ROUTE: Route = route!(
    GET "/v1/tablesdb/:databaseId/tables/:tableId/columns/:key",
    namespace: "tablesDB",
    name: "getColumn",
    sdk: "getColumn",
    scopes: &["tables.read", "collections.read", "columns.read", "attributes.read"],
    usage: "database/{request.databaseId}/table/{request.tableId}",
    action: action
);

async fn action(context: &mut Context) -> Result<Response> {
    Resource::Attribute.get(context, Api::Tables).await
}
