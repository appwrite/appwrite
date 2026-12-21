use appwrite_core::platform::Route;
use appwrite_core::platform::params::{RequiredText, Text};
use appwrite_core::{param, params};

use crate::PROVIDERS_WRITE;
use crate::http::fields::Field;

params! { spec Params {
    param!("providerId", Field::ProjectCustomId, "Provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", RequiredText(128), "Provider name."),
    param!("host", RequiredText(0), "SMTP hosts. Either a single hostname or multiple semicolon-delimited hostnames. You can also specify a different port for each host such as `smtp1.example.com:25;smtp2.example.com`. You can also specify encryption type, for example: `tls://smtp1.example.com:587;ssl://smtp2.example.com:465\"`. Hosts will be tried in order."),
    param!("port", Field::Port, "The default SMTP server port."),
    param!("username", Text(0, ""), "Authentication username."),
    param!("password", Field::Password, "Authentication password."),
    param!("encryption", Field::Encryption, "Encryption type. `tls` requires STARTTLS, `ssl` uses implicit TLS, and `none` sends mail and credentials in plaintext without STARTTLS. When omitted, autoTLS decides."),
    param!("autoTLS", Field::AutoTls, "Used when no encryption type is set. When true, upgrade with STARTTLS if the server offers it, and refuse authentication if it does not. When false, send mail and credentials in plaintext."),
    param!("mailer", Text(0, ""), "The value to use for the X-Mailer header."),
    param!("fromName", Field::DisplayName, "Sender Name."),
    param!("fromEmail", Field::Email, "Sender email address."),
    param!("replyToName", Field::DisplayName, "Name set in the reply to field for the mail. Default value is sender name."),
    param!("replyToEmail", Field::Email, "Email set in the reply to field for the mail. Default value is sender email."),
    param!("enabled", Field::NullableBool, "Set as enabled."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/smtp",
    name: "createSmtpProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create SMTP provider",
    description: "/docs/references/messaging/create-smtp-provider.md",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    sdk_current: "createSMTPProvider",
    sdk_aliases: &[("createSmtpProvider", "1.8.0")],
    serve: Php
);
