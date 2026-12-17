use appwrite_core::platform::Route;
use appwrite_core::platform::params::{RequiredText, Text};
use appwrite_core::{param, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Field;

params! { spec Params {
    param!("providerId", Field::ProviderId, "Provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", RequiredText(128), "Provider name."),
    param!("from", Field::Phone { allow_empty: false }, "Sender Phone number. Format this number with a leading '+' and a country code, e.g., +16175551212."),
    param!("username", Text(0, ""), "Textmagic username."),
    param!("apiKey", Text(0, ""), "Textmagic apiKey."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/textmagic",
    name: "createTextmagicProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create Textmagic provider",
    description: "/docs/references/messaging/create-textmagic-provider.md",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    serve: Php
);
