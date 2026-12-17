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
    param!("fromName", Text(128, ""), "Sender Name."),
    param!("fromEmail", Field::Email, "Sender email address. Its domain must be verified in the Bird workspace."),
    param!("replyToName", Text(128, ""), "Name set in the Reply To field for the mail. Default value is Sender Name."),
    param!("replyToEmail", Field::Email, "Email set in the Reply To field for the mail. Default value is Sender Email."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/bird-email/:providerId",
    name: "updateBirdEmailProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Bird email provider",
    description: "Update a Bird email provider by its unique ID.",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Php
);
