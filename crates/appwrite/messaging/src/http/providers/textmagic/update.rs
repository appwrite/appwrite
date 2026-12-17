use appwrite_core::platform::Route;
use appwrite_core::platform::params::{ProjectUid, Text};
use appwrite_core::{ok, param, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Field;

params! { spec Params {
    param!("providerId", ProjectUid, "Provider ID."),
    param!("name", Text(128, ""), "Provider name."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
    param!("username", Text(0, ""), "Textmagic username."),
    param!("apiKey", Text(0, ""), "Textmagic apiKey."),
    param!("from", Text(256, ""), "Sender number."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/textmagic/:providerId",
    name: "updateTextmagicProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Textmagic provider",
    description: "/docs/references/messaging/update-textmagic-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Php
);
