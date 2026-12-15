//! `GET /v1/tablesdb`.

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use utopia_http::Response;

use crate::Api;
use crate::http::schema::Resource;

pub const ROUTE: Route = route!(
    GET "/v1/tablesdb",
    namespace: "tablesDB",
    name: "listTablesDatabases",
    sdk: "list",
    scopes: &["databases.read"],
    usage: "",
    before_auth: crate::http::schema::database_route,
    action: action
);

async fn action(context: &mut Context) -> Result<Response> {
    Resource::Database.list(context, Api::Tables).await
}
