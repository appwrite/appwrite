//! `GET /v1/tablesdb/:databaseId/tables/:tableId/columns`.

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use utopia_http::Response;

use crate::Api;
use crate::http::schema::Resource;

pub const ROUTE: Route = route!(
    GET "/v1/tablesdb/:databaseId/tables/:tableId/columns",
    namespace: "tablesDB",
    name: "listColumns",
    sdk: "listColumns",
    scopes: &["tables.read", "collections.read", "columns.read", "attributes.read"],
    usage: "database/{request.databaseId}/table/{request.tableId}",
    action: action
);

async fn action(context: &mut Context) -> Result<Response> {
    Resource::Attribute.list(context, Api::Tables).await
}
