use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::schema;
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/databases/:databaseId",
    namespace: "databases",
    name: "deleteDatabase",
    sdk: "delete",
    scopes: &["databases.write"],
    event: Some("databases.[databaseId].delete"),
    audit: Some(Audit { event: "database.delete", resource: "database/{request.databaseId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}", before_auth: Some(schema::database_route), ..LABELS },
    summary: "Delete database",
    description: "/docs/references/databases/delete.md",
    group: "databases",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.delete" },
    sdk_aliases: &[],
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id } = params;

    schema::databases::delete(context, Api::Collections, &database_id).await
}
