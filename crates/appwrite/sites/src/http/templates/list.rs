//! `GET /v1/sites/templates`: `Modules/Sites/Http/Templates/XList.php`.

use appwrite_compute::inputs::MissingCatalog;
use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, StaticQueryList};
use appwrite_core::platform::{ActionContext, Group, Reply, Route};
use appwrite_core::{Result, ok, params, sites};
use utopia_http::Method;

use crate::LABELS;

params! { Params {
    queries: param!("queries", StaticQueryList(&collections::SITE_TEMPLATES, "SiteTemplates"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: key, name, useCases, frameworks"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/sites/templates",
    namespace: "sites",
    name: "listTemplates",
    sdk: "listTemplates",
    scopes: &["public"],
    groups: &[Group::Api],
    labels: LABELS,
    summary: "List templates",
    description: "List available site templates. You can use template details in [createSite](/docs/references/cloud/server-nodejs/sites#create) method.",
    group: "templates",
    auth: &["Admin"],
    params: Params,
    responses: &[ok!("templateSiteList")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { queries, total } = params;

    let Some(catalog) = context.site_templates() else {
        return Err(context.refuse(MissingCatalog));
    };
    let enabled = &context.config().sites_runtimes;
    let list = sites::list_templates(catalog, enabled, context.runtime_stages(), queries, total).await?;

    Ok(context.ok(&list))
}
