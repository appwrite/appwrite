use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::http::schema;
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", Uid, "Database ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/vectorsdb/:databaseId",
    namespace: "vectorsDB",
    name: "getVectorsDBDatabase",
    sdk: "get",
    scopes: &["vectorsdb.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}", before_auth: Some(schema::database_route), ..PRODUCT_LABELS },
    summary: "Get database",
    description: "/docs/references/vectorsdb/get.md",
    group: "vectorsdb",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("database")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    schema::get_database(&context.db()?, Api::Vectors, &params.database_id).await
}
