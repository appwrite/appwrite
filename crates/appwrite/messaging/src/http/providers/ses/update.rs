use appwrite_core::platform::Route;
use appwrite_core::platform::params::{ProjectUid, Text};
use appwrite_core::{ok, param, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Field;

params! { spec Params {
    param!("providerId", ProjectUid, "Provider ID."),
    param!("name", Text(128, ""), "Provider name."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
    param!("accessKey", Text(0, ""), "AWS access key ID."),
    param!("secretKey", Text(0, ""), "AWS secret access key."),
    param!("region", Text(128, ""), "AWS region, for example us-east-1."),
    param!("fromName", Text(128, ""), "Sender Name."),
    param!("fromEmail", Field::Email, "Sender email address."),
    param!("replyToName", Text(128, ""), "Name set in the Reply To field for the mail. Default value is Sender Name."),
    param!("replyToEmail", Text(128, ""), "Email set in the Reply To field for the mail. Default value is Sender Email."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/ses/:providerId",
    name: "updateSesProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Amazon SES provider",
    description: "/docs/references/messaging/update-ses-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Php
);
