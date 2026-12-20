//! `GET /v1/tablesdb/:databaseId/tables`.

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use utopia_http::Response;

use crate::Api;
use crate::http::schema::Resource;

pub const ROUTE: Route = route!(
    GET "/v1/tablesdb/:databaseId/tables",
    namespace: "tablesDB",
    name: "listTables",
    sdk: "listTables",
    scopes: &["tables.read", "collections.read"],
    usage: "database/{request.databaseId}",
    action: action
);

async fn action(context: &mut Context) -> Result<Response> {
    Resource::Collection.list(context, Api::Tables).await
}
