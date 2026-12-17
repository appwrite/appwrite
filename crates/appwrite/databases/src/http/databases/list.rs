//! `GET /v1/databases`.

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use utopia_http::Response;

use crate::Api;
use crate::http::schema::Resource;

pub const ROUTE: Route = route!(
    GET "/v1/databases",
    namespace: "databases",
    name: "listDatabases",
    sdk: "list",
    scopes: &["databases.read"],
    usage: "",
    before_auth: crate::http::schema::database_route,
    action: action
);

async fn action(context: &mut Context) -> Result<Response> {
    Resource::Database.list(context, Api::Collections).await
}
