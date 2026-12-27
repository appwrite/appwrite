use appwrite_core::platform::params::RequiredText;
use appwrite_core::platform::{Group, Route};
use appwrite_core::{ok, param, params};
use utopia_http::Method;

use crate::LABELS;

params! { spec Params {
    param!("templateId", RequiredText(128), "Template ID."),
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
    serve: Php,
);
