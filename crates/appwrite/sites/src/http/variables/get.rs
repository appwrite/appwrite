//! `GET /v1/sites/:siteId/variables/:variableId`: `Modules/Sites/Http/Variables/Get.php`.

use utopia_http::{Method, Response};

use appwrite_compute::model::{self, VARIABLE};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};

use crate::{GROUPS, LABELS, READ};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site unique ID."),
    variable_id: param!("variableId", ProjectUid, "Variable unique ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/sites/:siteId/variables/:variableId",
    namespace: "sites",
    name: "getVariable",
    sdk: "getVariable",
    scopes: READ,
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..LABELS },
    summary: "Get variable",
    description: "Get a variable by its unique ID.",
    group: "variables",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("variable")],
    serve: Rust(action),
);

/// `GET /v1/sites/:siteId/variables/:variableId`: a variable of the site.
async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        site_id,
        // The variable must belong to this site.
        variable_id,
    } = params;

    let db = context.db()?;
    let site = crate::http::site(&db, &site_id).await?;

    let variable = appwrite_compute::variables::get(&db, &site, "site", &variable_id).await?;

    model::render_one(context.render(), &VARIABLE, &variable, &[])
}
