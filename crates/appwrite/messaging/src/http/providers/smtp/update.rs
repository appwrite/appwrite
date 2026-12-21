use appwrite_core::platform::Route;
use appwrite_core::platform::params::{ProjectUid, Text};
use appwrite_core::{ok, param, params};

use crate::PROVIDERS_WRITE;
use crate::http::fields::Field;

params! { spec Params {
    param!("providerId", ProjectUid, "Provider ID."),
    param!("name", Text(128, ""), "Provider name."),
    param!("host", Text(0, ""), "SMTP hosts. Either a single hostname or multiple semicolon-delimited hostnames. You can also specify a different port for each host such as `smtp1.example.com:25;smtp2.example.com`. You can also specify encryption type, for example: `tls://smtp1.example.com:587;ssl://smtp2.example.com:465\"`. Hosts will be tried in order."),
    param!("port", Field::NullablePort, "SMTP port."),
    param!("username", Text(0, ""), "Authentication username."),
    param!("password", Field::Password, "Authentication password."),
    param!("encryption", Field::Encryption, "Encryption type. `tls` requires STARTTLS, `ssl` uses implicit TLS, and `none` sends mail and credentials in plaintext without STARTTLS. When omitted, the current setting is kept."),
    param!("autoTLS", Field::NullableBool, "Used when no encryption type is set. When true, upgrade with STARTTLS if the server offers it, and refuse authentication if it does not. When false, send mail and credentials in plaintext."),
    param!("mailer", Text(0, ""), "The value to use for the X-Mailer header."),
    param!("fromName", Text(128, ""), "Sender Name."),
    param!("fromEmail", Field::Email, "Sender email address."),
    param!("replyToName", Text(128, ""), "Name set in the Reply To field for the mail. Default value is Sender Name."),
    param!("replyToEmail", Text(128, ""), "Email set in the Reply To field for the mail. Default value is Sender Email."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/smtp/:providerId",
    name: "updateSmtpProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update SMTP provider",
    description: "/docs/references/messaging/update-smtp-provider.md",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    sdk_current: "updateSMTPProvider",
    sdk_aliases: &[("updateSmtpProvider", "1.8.0")],
    serve: Php
);
