//! `POST /v1/messaging/providers/bird-email`: `Modules/Messaging/Http/Providers/Bird/Email/Create.php`.

use utopia_http::Response;

use appwrite_core::platform::params::{OptionalEmail, ProjectCustomId, RequiredText, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, params};

use crate::PROVIDERS_WRITE;
use crate::http::providers::fields::{Choice, DisplayName};
use crate::http::providers::write::{Kind, NewProvider, Sender, text};

params! { Params {
    provider_id: param!("providerId", ProjectCustomId, "Provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", RequiredText(128), "Provider name."),
    api_key: param!("apiKey", Text(0, ""), "Bird workspace API key."),
    from_name: param!("fromName", DisplayName, "Sender Name."),
    from_email: param!("fromEmail", OptionalEmail, "Sender email address. Its domain must be verified in the Bird workspace."),
    reply_to_name: param!("replyToName", DisplayName, "Name set in the reply to field for the mail. Default value is sender name."),
    reply_to_email: param!("replyToEmail", OptionalEmail, "Email set in the reply to field for the mail. Default value is sender email."),
    enabled: param!("enabled", Choice, "Set as enabled."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/providers/bird-email",
    name: "createBirdEmailProvider",
    scopes: PROVIDERS_WRITE,
    event: "providers.[providerId].create",
    audit: ("provider.create", "provider/{response.$id}"),
    resource: "providers",
    summary: "Create Bird email provider",
    description: "Create a new Bird email provider. It sends email through Bird's email API with a workspace API key that holds the `emails:write` scope.",
    group: "providers",
    params: Params,
    responses: &[(201, "provider")],
    serve: Ready(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider_id, name, api_key, from_name, from_email, reply_to_name, reply_to_email, enabled } = params;

    let sender = Sender { from_name, from_email, reply_to_name, reply_to_email };
    NewProvider::new(Kind::BIRD_EMAIL, provider_id, name)
        .credentials([("apiKey", text(api_key))])
        .options(sender.all())
        .create(context, enabled == Some(true))
        .await
}
