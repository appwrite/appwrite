//! `PATCH /v1/messaging/providers/mailgun/:providerId`: `Modules/Messaging/Http/Providers/Mailgun/Update.php`.

use utopia_database::Value;
use utopia_http::Response;

use appwrite_core::platform::params::{OptionalEmail, ProjectUid, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::{Choice, Domain};
use crate::http::providers::write::{Kind, Revision, Sender, text};

params! { Params {
    provider_id: param!("providerId", ProjectUid, "Provider ID."),
    name: param!("name", Text(128, ""), "Provider name."),
    api_key: param!("apiKey", Text(0, ""), "Mailgun API Key."),
    domain: param!("domain", Domain, "Mailgun Domain."),
    is_eu_region: param!("isEuRegion", Choice, "Set as EU region."),
    enabled: param!("enabled", Choice, "Set as enabled."),
    from_name: param!("fromName", Text(128, ""), "Sender Name."),
    from_email: param!("fromEmail", OptionalEmail, "Sender email address."),
    reply_to_name: param!("replyToName", Text(128, ""), "Name set in the reply to field for the mail. Default value is sender name."),
    reply_to_email: param!("replyToEmail", Text(128, ""), "Email set in the reply to field for the mail. Default value is sender email."),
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
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        provider_id,
        name,
        api_key,
        domain,
        is_eu_region,
        enabled,
        from_name,
        from_email,
        reply_to_name,
        reply_to_email,
    } = params;

    let mut provider = Revision::load(context, Kind::MAILGUN, &provider_id, name).await?;
    provider.set_options(Sender { from_name, from_email, reply_to_name, reply_to_email }.sent());
    provider.set_credentials([
        ("isEuRegion", is_eu_region.map(Value::Bool)),
        ("apiKey", text(api_key)),
        ("domain", text(domain)),
    ]);

    provider.save(context, enabled).await
}
