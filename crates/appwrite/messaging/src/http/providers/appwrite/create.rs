use appwrite_core::platform::Route;
use appwrite_core::platform::params::RequiredText;
use appwrite_core::{param, params};

use crate::PROVIDERS_WRITE;
use crate::http::fields::{Field, MAX_QOS, PUSH_LEDGER_RETENTION, Setting};

params! { spec Params {
    param!("providerId", Field::ProjectCustomId, "Provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", RequiredText(128), "Provider name."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
    param!("qos", Setting(MAX_QOS), "Default QoS for topics on this provider (0 or 1). Null lets the subscriber choose."),
    param!("expiry", Setting(PUSH_LEDGER_RETENTION), "Default message retention in seconds for offline delivery. Max 7 days (604800). Applies to topics with a null expiry; the lowest across enabled Appwrite providers wins."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/appwrite",
    name: "createAppwriteProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create Appwrite provider",
    description: "/docs/references/messaging/create-appwrite-provider.md",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    serve: Php
);
