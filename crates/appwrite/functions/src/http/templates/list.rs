use appwrite_core::platform::params::{Bool, StaticQueries};
use appwrite_core::platform::{Group, Route};
use appwrite_core::{ok, param, params};
use utopia_http::Method;

use crate::LABELS;

params! { spec Params {
    param!("queries", StaticQueries("FunctionTemplates"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: id, name, useCases, runtimes"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/functions/templates",
    namespace: "functions",
    name: "listTemplates",
    sdk: "listTemplates",
    scopes: &["public"],
    groups: &[Group::Api],
    labels: LABELS,
    summary: "List templates",
    description: "List available function templates. You can use template details in [createFunction](/docs/references/cloud/server-nodejs/functions#create) method.",
    group: "templates",
    auth: &["Admin"],
    params: Params,
    responses: &[ok!("templateFunctionList")],
    serve: Php,
);
