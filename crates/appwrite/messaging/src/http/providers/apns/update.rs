use appwrite_core::platform::Route;
use appwrite_core::platform::params::{ProjectUid, Text};
use appwrite_core::{ok, param, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Field;

params! { spec Params {
    param!("providerId", ProjectUid, "Provider ID."),
    param!("name", Text(128, ""), "Provider name."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
    param!("authKey", Text(0, ""), "APNS authentication key."),
    param!("authKeyId", Text(0, ""), "APNS authentication key ID."),
    param!("teamId", Text(0, ""), "APNS team ID."),
    param!("bundleId", Text(0, ""), "APNS bundle ID."),
    param!("sandbox", Field::NullableBool, "Use APNS sandbox environment."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/apns/:providerId",
    name: "updateApnsProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update APNS provider",
    description: "/docs/references/messaging/update-apns-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    sdk_current: "updateAPNSProvider",
    sdk_aliases: &[("updateApnsProvider", "1.8.0")],
    serve: Php
);
