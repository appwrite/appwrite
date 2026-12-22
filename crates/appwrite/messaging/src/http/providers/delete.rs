use appwrite_core::platform::Route;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::{param, params};

use crate::PROVIDERS_WRITE;

params! { spec Params {
    param!("providerId", ProjectUid, "Provider ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/messaging/providers/:providerId",
    name: "deleteProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].delete",
    audit: ("provider.delete", "provider/{request.$providerId}"),
    resource: "providers",
    summary: "Delete provider",
    description: "/docs/references/messaging/delete-provider.md",
    group: "providers",
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Php
);
