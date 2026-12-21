use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("functionId", ProjectUid, "Function ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/functions/:functionId",
    namespace: "functions",
    name: "deleteFunction",
    sdk: "delete",
    scopes: &["functions.write"],
    event: Some("functions.[functionId].delete"),
    audit: Some(Audit { event: "function.delete", resource: "function/{request.functionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Delete function",
    description: "Delete a function by its unique ID.",
    group: "functions",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Php,
);
