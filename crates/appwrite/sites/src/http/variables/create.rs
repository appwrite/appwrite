//! `POST /v1/sites/:siteId/variables`: `Modules/Sites/Http/Variables/Create.php`.

use appwrite_compute::variables::{Content, Description, Key, NewVariable, Owner, Secret};
use appwrite_core::platform::params::{ProjectCustomId, ProjectUid};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::{GROUPS, LABELS};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site unique ID."),
    variable_id: param!("variableId", ProjectCustomId, "Variable ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    key: param!("key", Key, "Variable key. Letters, digits and underscores only, must not start with a digit. Max length: 255 chars."),
    value: param!("value", Content, "Variable value. Max length: 8192 chars."),
    secret: param!("secret", Secret, "Secret variables can be updated or deleted, but only sites can read them during build and runtime."),
    description: param!("description", Description, "Optional description for the variable."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/sites/:siteId/variables",
    namespace: "sites",
    name: "createVariable",
    sdk: "createVariable",
    scopes: &["sites.write"],
    event: Some("variables.[variableId].create"),
    audit: Some(Audit { event: "variable.create", resource: "site/{request.siteId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..LABELS },
    summary: "Create variable",
    description: "Create a new site variable. These variables can be accessed during build and runtime (server-side rendering) as environment variables.",
    group: "variables",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "variable")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { site_id, variable_id, key, value, secret, description } = params;

    let site = crate::http::site(&context.db()?, &site_id).await?;
    let variable = NewVariable { id: variable_id, key, value, secret, description };
    let owner = Owner { collection: "sites", kind: "site", resource: &site };

    owner.create(context, variable).await
}
