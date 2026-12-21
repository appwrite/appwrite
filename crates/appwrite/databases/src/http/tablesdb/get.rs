//! `GET /v1/tablesdb/:databaseId`.

use appwrite_core::ok;
use appwrite_core::platform::{Labels, Route};
use utopia_http::Method;

use crate::http::databases::get::{Params, action};
use crate::http::schema;
use crate::{GROUPS, LABELS};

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
