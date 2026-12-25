//! `GET /v1/tablesdb/:databaseId`.

use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok};
use utopia_http::{Method, Response};

use crate::http::databases::get::{Params, get};
use crate::http::schema;
use crate::{Api, GROUPS, LABELS};

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/tablesdb/:databaseId",
    namespace: "tablesDB",
    name: "getTablesDatabase",
    sdk: "get",
    scopes: &["databases.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}", before_auth: Some(schema::database_route), ..LABELS },
    summary: "Get database",
    description: "/docs/references/tablesdb/get.md",
    group: "tablesdb",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[ok!("database")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    get(context, Api::Tables, params).await
}
