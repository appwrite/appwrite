//! `GET /v1/databases/:databaseId`.

use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::http::schema;
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/databases/:databaseId",
    namespace: "databases",
    name: "getDatabase",
    sdk: "get",
    scopes: &["databases.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}", before_auth: Some(schema::database_route), ..LABELS },
    summary: "Get database",
    description: "/docs/references/databases/get.md",
    group: "databases",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[ok!("database")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.get" },
    sdk_aliases: &[],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    get(context, Api::Collections, params).await
}

/// `Databases\Get::action()`.
pub(crate) async fn get(context: &mut ActionContext<'_>, api: Api, params: Params) -> Result<Response> {
    let Params { database_id } = params;

    let db = context.db()?;

    schema::get_database(&db, api, &database_id).await
}
