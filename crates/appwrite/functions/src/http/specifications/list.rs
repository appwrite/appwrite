use appwrite_compute::specifications::SpecificationType;
use appwrite_core::platform::Route;
use appwrite_core::platform::params::Bool;
use appwrite_core::{ok, param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("type", SpecificationType, "Specification type to list. Can be one of: runtimes, builds. Defaults to runtimes."),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/functions/specifications",
    namespace: "functions",
    name: "listSpecifications",
    sdk: "listSpecifications",
    scopes: &["functions.read"],
    groups: GROUPS,
    labels: LABELS,
    summary: "List specifications",
    description: "List allowed function specifications for this instance.",
    group: "runtimes",
    auth: &["Key", "Admin"],
    params: Params,
    responses: &[ok!("specificationList")],
    serve: Php,
);
