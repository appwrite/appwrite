//! `PUT /v1/sites/:siteId/variables/:variableId`: `Modules/Sites/Http/Variables/Update.php`.

use appwrite_compute::inputs::{KeptFlag, KeptText, KeptVariableKey};
use appwrite_compute::model::{self, VARIABLE};
use appwrite_compute::variables::{self, Values};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::{GROUPS, LABELS};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site unique ID."),
    variable_id: param!("variableId", ProjectUid, "Variable unique ID."),
    key: param!("key", KeptVariableKey, "Variable key. Letters, digits and underscores only, must not start with a digit. Max length: 255 chars."),
    value: param!("value", KeptText(8192), "Variable value. Max length: 8192 chars."),
    secret: param!("secret", KeptFlag, "Secret variables can be updated or deleted, but only sites can read them during build and runtime."),
    description: param!("description", KeptText(1024), "Optional description for the variable."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/sites/:siteId/variables/:variableId",
    namespace: "sites",
    name: "updateVariable",
    sdk: "updateVariable",
    scopes: &["sites.write"],
    event: Some("variables.[variableId].update"),
    audit: Some(Audit { event: "variable.update", resource: "site/{request.siteId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..LABELS },
    summary: "Update variable",
    description: "Update variable by its unique ID.",
    group: "variables",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(200, "variable")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { site_id, variable_id, key, value, secret, description } = params;

    let db = context.db()?;
    let site = crate::http::site(&db, &site_id).await?;
    let variable = variables::get(&db, &site, "site", &variable_id).await?;
    let values = Values { key, value, secret, description };
    variables::check_update(&variable, &values)?;

    context.commit();
    let outdated = values.needs_deployment();
    let variable = variables::update(&db, &site, "site", variable.id(), values).await?;
    if outdated {
        crate::http::outdate(&db, &site).await?;
    }
    context.event_param("variableId", variable.id());

    model::render_one(context.render(), &VARIABLE, &variable, &[])
}
