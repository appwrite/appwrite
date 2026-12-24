//! `POST /v1/messaging/providers/smtp`: `Modules/Messaging/Http/Providers/Smtp/Create.php`.

use utopia_database::Value;
use utopia_http::Response;

use appwrite_core::platform::params::{OptionalEmail, ProjectCustomId, RequiredText, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::{Choice, DisplayName, Encryption, Password, Port, Switch};
use crate::http::providers::smtp::host;
use crate::http::providers::write::{Kind, NewProvider, Sender, text};

params! { Params {
    provider_id: param!("providerId", ProjectCustomId, "Provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", RequiredText(128), "Provider name."),
    host: param!("host", RequiredText(0), "SMTP hosts. Either a single hostname or multiple semicolon-delimited hostnames. You can also specify a different port for each host such as `smtp1.example.com:25;smtp2.example.com`. You can also specify encryption type, for example: `tls://smtp1.example.com:587;ssl://smtp2.example.com:465\"`. Hosts will be tried in order."),
    port: param!("port", Port, "The default SMTP server port."),
    username: param!("username", Text(0, ""), "Authentication username."),
    password: param!("password", Password, "Authentication password."),
    encryption: param!("encryption", Encryption, "Encryption type. `tls` requires STARTTLS, `ssl` uses implicit TLS, and `none` sends mail and credentials in plaintext without STARTTLS. When omitted, autoTLS decides."),
    auto_tls: param!("autoTLS", Switch(true), "Used when no encryption type is set. When true, upgrade with STARTTLS if the server offers it, and refuse authentication if it does not. When false, send mail and credentials in plaintext."),
    mailer: param!("mailer", Text(0, ""), "The value to use for the X-Mailer header."),
    from_name: param!("fromName", DisplayName, "Sender Name."),
    from_email: param!("fromEmail", OptionalEmail, "Sender email address."),
    reply_to_name: param!("replyToName", DisplayName, "Name set in the reply to field for the mail. Default value is sender name."),
    reply_to_email: param!("replyToEmail", OptionalEmail, "Email set in the reply to field for the mail. Default value is sender email."),
    enabled: param!("enabled", Choice, "Set as enabled."),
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
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        provider_id,
        name,
        host,
        port,
        username,
        password,
        encryption,
        auto_tls,
        mailer,
        from_name,
        from_email,
        reply_to_name,
        reply_to_email,
        enabled,
    } = params;

    host::check(&host).await?;

    let sender = Sender { from_name, from_email, reply_to_name, reply_to_email };
    NewProvider::new(Kind::SMTP, provider_id, name)
        .credentials([
            ("port", Some(Value::Int(port))),
            ("username", Some(Value::from(username.as_str()))),
            ("password", Some(Value::from(password.as_str()))),
            ("host", text(host)),
        ])
        .options(sender.all())
        .options([
            ("encryption", Some(Value::from(encryption.as_str()))),
            ("autoTLS", Some(Value::Bool(auto_tls))),
            ("mailer", Some(Value::from(mailer.as_str()))),
        ])
        .create(context, enabled == Some(true))
        .await
}
