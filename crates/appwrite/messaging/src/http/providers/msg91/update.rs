use appwrite_core::platform::Route;
use appwrite_core::platform::params::{ProjectUid, Text};
use appwrite_core::{ok, param, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Field;

params! { spec Params {
    param!("providerId", ProjectUid, "Provider ID."),
    param!("name", Text(128, ""), "Provider name."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
    param!("templateId", Text(0, ""), "Msg91 template ID."),
    param!("senderId", Text(0, ""), "Msg91 sender ID."),
    param!("authKey", Text(0, ""), "Msg91 auth key."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/msg91/:providerId",
    name: "updateMsg91Provider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Msg91 provider",
    description: "/docs/references/messaging/update-msg91-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Php
);
