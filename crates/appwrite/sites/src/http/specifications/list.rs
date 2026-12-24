//! `GET /v1/sites/specifications`: `Modules/Sites/Http/Specifications/XList.php`.

use appwrite_compute::specifications::{self, SpecificationType};
use appwrite_core::platform::params::Bool;
use appwrite_core::platform::{ActionContext, Reply, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { Params {
    kind: param!("type", SpecificationType, "Specification type to list. Can be one of: runtimes, builds. Defaults to runtimes."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/sites/specifications",
    namespace: "sites",
    name: "listSpecifications",
    sdk: "listSpecifications",
    scopes: &["sites.read"],
    groups: GROUPS,
    labels: LABELS,
    summary: "List specifications",
    description: "List allowed site specifications for this instance.",
    group: "frameworks",
    auth: &["Key", "Admin"],
    params: Params,
    responses: &[ok!("specificationList")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params {
        // The plan's list of the sizes asked for.
        kind,
        total,
    } = params;

    let list = specifications::list(context.plan().as_ref(), context.config(), kind, total);

    Ok(context.ok(&list))
}
