//! `PATCH /v1/messaging/providers/smtp/:providerId`: `Modules/Messaging/Http/Providers/Smtp/Update.php`.

use utopia_database::Value;
use utopia_http::Response;

use appwrite_core::platform::params::{OptionalEmail, ProjectUid, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::{Choice, Encryption, NewPort, Password};
use crate::http::providers::smtp::host;
use crate::http::providers::write::{Kind, Revision, Sender, text};

params! { Params {
    provider_id: param!("providerId", ProjectUid, "Provider ID."),
    name: param!("name", Text(128, ""), "Provider name."),
    host: param!("host", Text(0, ""), "SMTP hosts. Either a single hostname or multiple semicolon-delimited hostnames. You can also specify a different port for each host such as `smtp1.example.com:25;smtp2.example.com`. You can also specify encryption type, for example: `tls://smtp1.example.com:587;ssl://smtp2.example.com:465\"`. Hosts will be tried in order."),
    port: param!("port", NewPort, "SMTP port."),
    username: param!("username", Text(0, ""), "Authentication username."),
    password: param!("password", Password, "Authentication password."),
    encryption: param!("encryption", Encryption, "Encryption type. `tls` requires STARTTLS, `ssl` uses implicit TLS, and `none` sends mail and credentials in plaintext without STARTTLS. When omitted, the current setting is kept."),
    auto_tls: param!("autoTLS", Choice, "Used when no encryption type is set. When true, upgrade with STARTTLS if the server offers it, and refuse authentication if it does not. When false, send mail and credentials in plaintext."),
    mailer: param!("mailer", Text(0, ""), "The value to use for the X-Mailer header."),
    from_name: param!("fromName", Text(128, ""), "Sender Name."),
    from_email: param!("fromEmail", OptionalEmail, "Sender email address."),
    reply_to_name: param!("replyToName", Text(128, ""), "Name set in the Reply To field for the mail. Default value is Sender Name."),
    reply_to_email: param!("replyToEmail", Text(128, ""), "Email set in the Reply To field for the mail. Default value is Sender Email."),
    enabled: param!("enabled", Choice, "Set as enabled."),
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

    let mut provider = Revision::load(context, Kind::SMTP, &provider_id, name).await?;
    provider.set_options([
        ("encryption", text(encryption)),
        ("autoTLS", auto_tls.map(Value::Bool)),
        ("mailer", text(mailer)),
    ]);
    provider.set_options(Sender { from_name, from_email, reply_to_name, reply_to_email }.sent());
    provider.set_credentials([
        ("host", text(host)),
        ("port", port.map(Value::Int)),
        ("username", text(username)),
        ("password", text(password)),
    ]);

    provider.save(context, enabled).await
}
