//! `POST /v1/sites/:siteId/variables`: `Modules/Sites/Http/Variables/Create.php`.

use appwrite_compute::inputs::{Flag, OptionalText, VariableKey, VariableValue};
use appwrite_compute::model::{self, VARIABLE};
use appwrite_compute::variables::{self, Values};
use appwrite_core::database::unique_id;
use appwrite_core::platform::params::{ProjectCustomId, ProjectUid};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response, StatusCode};

use crate::{GROUPS, LABELS};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site unique ID."),
    variable_id: param!("variableId", ProjectCustomId, "Variable ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    key: param!("key", VariableKey, "Variable key. Letters, digits and underscores only, must not start with a digit. Max length: 255 chars."),
    value: param!("value", VariableValue, "Variable value. Max length: 8192 chars."),
    secret: param!("secret", Flag(true), "Secret variables can be updated or deleted, but only sites can read them during build and runtime."),
    description: param!("description", OptionalText(1024), "Optional description for the variable."),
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
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { site_id, variable_id, key, value, secret, description } = params;

    let db = context.db()?;
    let site = crate::http::site(&db, &site_id).await?;

    let id = if variable_id == "unique()" { unique_id() } else { variable_id };
    let permissions = context.team_permissions();
    let values = Values { key: Some(key), value: Some(value), secret: Some(secret), description: Some(description) };

    context.commit();
    let variable = variables::create(&db, &site, "site", &id, &permissions, values).await?;
    crate::http::outdate(&db, &site).await?;
    context.event_param("variableId", variable.id());

    let mut response = model::render_one(context.render(), &VARIABLE, &variable, &[])?;
    response.set_status(StatusCode::CREATED);
    Ok(response)
}
