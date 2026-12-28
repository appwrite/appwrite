//! `GET /v1/sites/:siteId`: `Modules/Sites/Http/Sites/Get.php`.

use appwrite_compute::model::{self, SITE};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::{GROUPS, LABELS, READ};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/sites/:siteId",
    namespace: "sites",
    name: "getSite",
    sdk: "get",
    scopes: READ,
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..LABELS },
    summary: "Get site",
    description: "Get a site by its unique ID.",
    group: "sites",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("site")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { site_id } = params;

    let db = context.db()?;

    let site = crate::http::site(&db, &site_id).await?;

    model::render_one(context.render(), &SITE, &site, context.site_attributes())
}
