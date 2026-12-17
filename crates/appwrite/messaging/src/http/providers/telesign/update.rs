use appwrite_core::platform::Route;
use appwrite_core::platform::params::{ProjectUid, Text};
use appwrite_core::{ok, param, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Field;

params! { spec Params {
    param!("providerId", ProjectUid, "Provider ID."),
    param!("name", Text(128, ""), "Provider name."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
    param!("customerId", Text(0, ""), "Telesign customer ID."),
    param!("apiKey", Text(0, ""), "Telesign API key."),
    param!("from", Text(256, ""), "Sender number."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/telesign/:providerId",
    name: "updateTelesignProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Telesign provider",
    description: "/docs/references/messaging/update-telesign-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Php
);
