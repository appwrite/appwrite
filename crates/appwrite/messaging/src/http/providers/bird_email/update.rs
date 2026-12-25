//! `PATCH /v1/messaging/providers/bird-email/:providerId`: `Modules/Messaging/Http/Providers/Bird/Email/Update.php`.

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
    api_key: param!("apiKey", Text(0, ""), "Bird workspace API key."),
    from_name: param!("fromName", Text(128, ""), "Sender Name."),
    from_email: param!("fromEmail", OptionalEmail, "Sender email address. Its domain must be verified in the Bird workspace."),
    reply_to_name: param!("replyToName", Text(128, ""), "Name set in the Reply To field for the mail. Default value is Sender Name."),
    reply_to_email: param!("replyToEmail", OptionalEmail, "Email set in the Reply To field for the mail. Default value is Sender Email."),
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
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, enabled, api_key, from_name, from_email, reply_to_name, reply_to_email } = params;

    let mut provider = Revision::load(context, Kind::BIRD_EMAIL, &provider_id, name).await?;
    provider.set_options(Sender { from_name, from_email, reply_to_name, reply_to_email }.sent());
    provider.set_credentials([("apiKey", text(api_key))]);

    provider.save(context, enabled).await
}
