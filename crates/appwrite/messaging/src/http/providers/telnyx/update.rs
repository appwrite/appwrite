use appwrite_core::platform::Route;
use appwrite_core::platform::params::{ProjectUid, Text};
use appwrite_core::{ok, param, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Field;

params! { spec Params {
    param!("providerId", ProjectUid, "Provider ID."),
    param!("name", Text(128, ""), "Provider name."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
    param!("apiKey", Text(0, ""), "Telnyx API key."),
    param!("from", Field::Phone { allow_empty: true }, "Sender Phone number. Format this number with a leading '+' and a country code, e.g., +16175551212."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/telnyx/:providerId",
    name: "updateTelnyxProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Telnyx provider",
    description: "Update the Telnyx provider.",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Php
);
