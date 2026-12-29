//! `PATCH /v1/messaging/providers/mailtrap/:providerId`: `Modules/Messaging/Http/Providers/Mailtrap/Update.php`.

use utopia_database::Value;
use utopia_http::Response;

use appwrite_core::platform::params::{OptionalEmail, ProjectUid, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::Choice;
use crate::http::providers::write::{Kind, Revision, Sender, text};

params! { Params {
    provider_id: param!("providerId", ProjectUid, "Provider ID."),
    name: param!("name", Text(128, ""), "Provider name."),
    enabled: param!("enabled", Choice, "Set as enabled."),
    api_key: param!("apiKey", Text(0, ""), "Mailtrap API token."),
    is_eu_region: param!("isEuRegion", Choice, "Set to true if the Mailtrap account is in the EU region."),
    from_name: param!("fromName", Text(128, ""), "Sender Name."),
    from_email: param!("fromEmail", OptionalEmail, "Sender email address. Its domain must be verified in Mailtrap."),
    reply_to_name: param!("replyToName", Text(128, ""), "Name set in the Reply To field for the mail. Default value is Sender Name."),
    reply_to_email: param!("replyToEmail", OptionalEmail, "Email set in the Reply To field for the mail. Default value is Sender Email."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/messaging/providers/mailtrap/:providerId",
    name: "updateMailtrapProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].update",
    audit: ("provider.update", "provider/{response.$id}"),
    resource: "providers",
    summary: "Update Mailtrap provider",
    description: "Update a Mailtrap provider by its unique ID.",
    group: "providers",
    params: Params,
    responses: &[ok!("provider")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        provider_id,
        name,
        enabled,
        api_key,
        is_eu_region,
        from_name,
        from_email,
        reply_to_name,
        reply_to_email,
    } = params;

    let mut provider = Revision::load(context, Kind::MAILTRAP, &provider_id, name).await?;
    provider.set_options(Sender { from_name, from_email, reply_to_name, reply_to_email }.sent());
    provider.set_credentials([("isEuRegion", is_eu_region.map(Value::Bool)), ("apiKey", text(api_key))]);

    provider.save(context, enabled).await
}
