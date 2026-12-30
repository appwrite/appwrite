//! `GET /v1/sites/templates/:templateId`: `Modules/Sites/Http/Templates/Get.php`.

use appwrite_compute::inputs::MissingCatalog;
use appwrite_core::platform::params::RequiredText;
use appwrite_core::platform::{ActionContext, Group, Reply, Route};
use appwrite_core::{Result, ok, params, sites};
use utopia_http::Method;

use crate::LABELS;

params! { Params {
    template_id: param!("templateId", RequiredText(128), "Template ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/sites/templates/:templateId",
    namespace: "sites",
    name: "getTemplate",
    sdk: "getTemplate",
    scopes: &["public"],
    groups: &[Group::Api],
    labels: LABELS,
    summary: "Get site template",
    description: "Get a site template using ID. You can use template details in [createSite](/docs/references/cloud/server-nodejs/sites#create) method.",
    group: "templates",
    auth: &["Admin"],
    params: Params,
    responses: &[ok!("templateSite")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { template_id } = params;

    let Some(catalog) = context.site_templates() else {
        return Err(context.refuse(MissingCatalog));
    };
    let enabled = &context.config().sites_runtimes;
    let template = sites::template(catalog, enabled, context.runtime_stages(), &template_id)?;

    Ok(context.ok(&template))
}
