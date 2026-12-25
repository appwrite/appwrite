use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{NewName, UpdateDescription, UpdateEnabled};
use crate::http::schema;
use crate::{Api, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    name: param!("name", NewName, "Database name. Max length: 128 chars."),
    enabled: param!("enabled", UpdateEnabled, "Is database enabled? When set to 'disabled', users cannot access the database but Server SDKs with an API key can still read and write to the database. No data is lost when this is toggled. By default, the current setting is kept."),
    description: param!("description", UpdateDescription, "Optional description for the database."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/documentsdb/:databaseId",
    namespace: "documentsDB",
    name: "updateDocumentsDBDatabase",
    sdk: "update",
    scopes: &["documentsdb.write"],
    event: Some("databases.[databaseId].update"),
    audit: Some(Audit { event: "database.update", resource: "database/{response.$id}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{response.$id}", before_auth: Some(schema::database_route), ..PRODUCT_LABELS },
    summary: "Update database",
    description: "/docs/references/documentsdb/update.md",
    group: "documentsdb",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(200, "database")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, name, enabled, description } = params;
    schema::databases::update(context, Api::Documents, &database_id, Some(name), enabled, description).await
}
