//! `GET /v1/tablesdb/:databaseId`.

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use utopia_http::Response;

use crate::Api;
use crate::http::schema::Resource;

pub const ROUTE: Route = route!(
    GET "/v1/tablesdb/:databaseId",
    namespace: "tablesDB",
    name: "getTablesDatabase",
    sdk: "get",
    scopes: &["databases.read"],
    usage: "database/{request.databaseId}",
    before_auth: crate::http::schema::database_route,
    action: action
);

async fn action(context: &mut Context) -> Result<Response> {
    Resource::Database.get(context, Api::Tables).await
}
