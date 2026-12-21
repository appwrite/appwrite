use appwrite_core::platform::Route;
use appwrite_core::platform::params::RequiredText;
use appwrite_core::{ok, param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("templateId", RequiredText(128), "Template ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/functions/templates/:templateId",
    namespace: "functions",
    name: "getTemplate",
    sdk: "getTemplate",
    scopes: &["public"],
    groups: GROUPS,
    labels: LABELS,
    summary: "Get function template",
    description: "Get a function template using ID. You can use template details in [createFunction](/docs/references/cloud/server-nodejs/functions#create) method.",
    group: "templates",
    auth: &["Admin"],
    params: Params,
    responses: &[ok!("templateFunction")],
    serve: Php,
);
