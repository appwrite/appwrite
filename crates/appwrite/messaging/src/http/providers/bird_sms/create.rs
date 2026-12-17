use appwrite_core::platform::Route;
use appwrite_core::platform::params::{RequiredText, Text};
use appwrite_core::{param, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Field;

params! { spec Params {
    param!("providerId", Field::ProviderId, "Provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", RequiredText(128), "Provider name."),
    param!("from", Text(256, ""), "Sender phone number or alphanumeric sender ID. Format phone numbers with a leading '+' and a country code, e.g., +16175551212."),
    param!("apiKey", Text(0, ""), "Bird workspace API key."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/bird-sms",
    name: "createBirdSMSProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create Bird SMS provider",
    description: "Create a new Bird SMS provider. It sends SMS through Bird with a workspace API key that holds the `sms:write` scope.",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    serve: Php
);
