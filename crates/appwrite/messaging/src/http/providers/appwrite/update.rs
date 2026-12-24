use appwrite_core::platform::Route;
use appwrite_core::platform::params::{ProjectUid, Text};
use appwrite_core::{ok, param, params};

use crate::PROVIDERS_WRITE;
use crate::http::fields::{Field, MAX_QOS, PUSH_LEDGER_RETENTION, Setting};

params! { spec Params {
    param!("providerId", ProjectUid, "Provider ID."),
    param!("name", Text(128, ""), "Provider name."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
    param!("qos", Setting(MAX_QOS), "Default QoS for topics on this provider (0 or 1). Null lets the subscriber choose."),
    param!("expiry", Setting(PUSH_LEDGER_RETENTION), "Default message retention in seconds for offline delivery. Max 7 days (604800). Applies to topics with a null expiry; the lowest across enabled Appwrite providers wins."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/appwrite/:providerId",
    name: "updateAppwriteProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Appwrite provider",
    description: "/docs/references/messaging/update-appwrite-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Php
);
