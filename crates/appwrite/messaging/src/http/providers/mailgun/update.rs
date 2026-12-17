use appwrite_core::platform::Route;
use appwrite_core::platform::params::{ProjectUid, Text};
use appwrite_core::{ok, param, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Field;

params! { spec Params {
    param!("providerId", ProjectUid, "Provider ID."),
    param!("name", Text(128, ""), "Provider name."),
    param!("apiKey", Text(0, ""), "Mailgun API Key."),
    param!("domain", Field::Domain, "Mailgun Domain."),
    param!("isEuRegion", Field::NullableBool, "Set as EU region."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
    param!("fromName", Text(128, ""), "Sender Name."),
    param!("fromEmail", Field::Email, "Sender email address."),
    param!("replyToName", Text(128, ""), "Name set in the reply to field for the mail. Default value is sender name."),
    param!("replyToEmail", Text(128, ""), "Email set in the reply to field for the mail. Default value is sender email."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/mailgun/:providerId",
    name: "updateMailgunProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Mailgun provider",
    description: "/docs/references/messaging/update-mailgun-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Php
);
