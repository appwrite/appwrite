use appwrite_core::platform::Route;
use appwrite_core::platform::params::{ProjectUid, Text};
use appwrite_core::{ok, param, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Field;

params! { spec Params {
    param!("providerId", ProjectUid, "Provider ID."),
    param!("name", Text(128, ""), "Provider name."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
    param!("serviceAccountJSON", Field::Fcm, "FCM service account JSON."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/fcm/:providerId",
    name: "updateFcmProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update FCM provider",
    description: "/docs/references/messaging/update-fcm-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    sdk_current: "updateFCMProvider",
    sdk_aliases: &[("updateFcmProvider", "1.8.0")],
    serve: Php
);
