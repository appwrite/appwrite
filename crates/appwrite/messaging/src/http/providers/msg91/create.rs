use appwrite_core::platform::Route;
use appwrite_core::platform::params::{RequiredText, Text};
use appwrite_core::{param, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Field;

params! { spec Params {
    param!("providerId", Field::ProviderId, "Provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", RequiredText(128), "Provider name."),
    param!("templateId", Text(0, ""), "Msg91 template ID"),
    param!("senderId", Text(0, ""), "Msg91 sender ID."),
    param!("authKey", Text(0, ""), "Msg91 auth key."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/msg91",
    name: "createMsg91Provider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create Msg91 provider",
    description: "/docs/references/messaging/create-msg91-provider.md",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    serve: Php
);
