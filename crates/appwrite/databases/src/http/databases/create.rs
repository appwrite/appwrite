use appwrite_core::platform::params::{ProjectCustomId, RequiredText, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{Description, Enabled};
use crate::http::schema;
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectCustomId, "Unique Id. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", RequiredText(128), "Database name. Max length: 128 chars."),
    enabled: param!("enabled", Enabled, "Is the database enabled? When set to 'disabled', users cannot access the database but Server SDKs with an API key can still read and write to the database. No data is lost when this is toggled."),
    description: param!("description", Description, "Optional description for the database."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases",
    namespace: "databases",
    name: "createDatabase",
    sdk: "create",
    scopes: &["databases.write"],
    event: Some("databases.[databaseId].create"),
    audit: Some(Audit { event: "database.create", resource: "database/{response.$id}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{response.$id}", before_auth: Some(schema::database_route), ..LABELS },
    summary: "Create database",
    description: "/docs/references/databases/create.md",
    group: "databases",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "database")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.create" },
    sdk_aliases: &[],
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, name, enabled, description } = params;

    schema::databases::create(context, Api::Collections, database_id, &name, enabled, &description).await
}
