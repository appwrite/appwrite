use appwrite_core::platform::Route;
use appwrite_core::platform::params::{RequiredText, Text};
use appwrite_core::{param, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Field;

params! { spec Params {
    param!("providerId", Field::ProviderId, "Provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", RequiredText(128), "Provider name."),
    param!("apiKey", Text(0, ""), "Mailgun API Key."),
    param!("domain", Field::Domain, "Mailgun Domain."),
    param!("isEuRegion", Field::NullableBool, "Set as EU region."),
    param!("fromName", Field::DisplayName, "Sender Name."),
    param!("fromEmail", Field::Email, "Sender email address."),
    param!("replyToName", Field::DisplayName, "Name set in the reply to field for the mail. Default value is sender name. Reply to name must have reply to email as well."),
    param!("replyToEmail", Field::Email, "Email set in the reply to field for the mail. Default value is sender email. Reply to email must have reply to name as well."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/mailgun",
    name: "createMailgunProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create Mailgun provider",
    description: "/docs/references/messaging/create-mailgun-provider.md",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    serve: Php
);
