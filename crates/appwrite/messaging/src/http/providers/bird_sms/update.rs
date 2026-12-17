use appwrite_core::platform::Route;
use appwrite_core::platform::params::{ProjectUid, Text};
use appwrite_core::{ok, param, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Field;

params! { spec Params {
    param!("providerId", ProjectUid, "Provider ID."),
    param!("name", Text(128, ""), "Provider name."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
    param!("apiKey", Text(0, ""), "Bird workspace API key."),
    param!("from", Text(256, ""), "Sender phone number or alphanumeric sender ID. Format phone numbers with a leading '+' and a country code, e.g., +16175551212."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/bird-sms/:providerId",
    name: "updateBirdSMSProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Bird SMS provider",
    description: "Update a Bird SMS provider by its unique ID.",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Php
);
