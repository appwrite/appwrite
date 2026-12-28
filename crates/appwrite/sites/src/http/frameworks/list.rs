use appwrite_core::platform::params::{Bool, StaticQueries};
use appwrite_core::platform::{Group, Route};
use appwrite_core::{ok, param, params};
use utopia_http::Method;

use crate::LABELS;

params! { spec Params {
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    param!("queries", StaticQueries("SiteFrameworks"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: key, name, buildRuntime, runtimes"),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/sites/frameworks",
    namespace: "sites",
    name: "listFrameworks",
    sdk: "listFrameworks",
    scopes: &["public"],
    groups: &[Group::Api],
    labels: LABELS,
    summary: "List frameworks",
    description: "Get a list of all frameworks that are currently available on the server instance.",
    group: "frameworks",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("frameworkList")],
    serve: Php,
);
